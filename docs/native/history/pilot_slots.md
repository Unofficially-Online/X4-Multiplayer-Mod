# Pilot slots: history

What was found, and why the code is the way it is. The module: `src/native/engine/players/slots/pilot_slots.h` and
its parts in `players/slots/pilot_slots/`. Newest last; the mechanisms in X4 that the code relies on are at the end.

## 29-30 Oct: the design

Slot 1 flies through the canonical player (the Universe singleton). Every other stock slot k gets its own U::Player P_k
and its own PlayerController C_k on its ship, and X4's own player control path runs for it on every client inside a
slot scope:
- scope k: the image regions of the player block (virtual_players: classes SIM, DEVICE, LOCAL) exchanged with slot
  k's store, and the singleton Universe `+0x230` = P_k. Leaving puts every byte back (the canonical block is hashed
  before and after) and the singleton is slot 1's player again. Only the frame thread opens a scope, never nested,
  never inside `0xd95180` (the reentry flag `0x38f4db4` clear).
- seat: from take-1 to the release, for `0x9fc550` / `0x55b150` / `0x9f7860` (the player's controller and ship) and
  for a camera anchored on P_k: P_k's parent `+0x70` = the cockpit room of slot k's ship (`+0x410`, class 0x19, as
  `0x716670` seats; the ship itself when it has none) and its controlled-object vector `+0x308` = {ship k} at the
  pilot post's index. Upward pointers only: the room's child list does not hold P_k, so no tree walk reaches it.

P_k is built by X4's factory (the construct spike) at take-2, never connected to the component tree (no Player::Move,
no PlayerCreatedEvent). At take-1, inside scope k, the ship's own take-control (vtable slot 1074,
Defensible::vfunc1074 `0x4ed040` -> Controllable `0x4500a0`) creates C_k exactly as for the local player (the bank
reset `0xd84c20` and the environment `0xd8dfe0` then initialise slot k's store). C_k then gets a private copy of the
PlayerController vtable:
- slots 33/34/35/36 (upkeep, environment, owner, environment change): inside scope k;
- slots 6/7/10 (transform, velocity, acceleration, with an inlined `0xd8dd50` test of the global bank): a per-slot
  route: the original inside scope k, else the Agent base or the PlayerController branch (a copy of the prologue
  jumping to the flight-control continuation), chosen by slot k's predicate at its last scope exit. Off-thread
  readers (physics, pathing) never see a swapped global;
- slots 49/50/14/23 (assist, Agent mode, smoothed throttle, no highway): outside scope k, slot k's answers taken at
  its last scope exit;
- every other slot: a counting jump to the stock entry, split into simulating (getters_out, with their callers:
  PILOT_STOCK_CALLERS) and rendering (getters_render). The verdict on them was that they were safe as they are.
`0xd8dd50` itself (pilot_native's authority patch) answers C_k from its snapshot.

Per frame on every client, in fixed slot order: after slot 1's replay, scope k replays slot k's events of this tick;
C_k's upkeep runs in scope k (the tree phase calls slot 33); the call of `0xd95180` at `0x9fe2d7` is re-pointed
(near-page jump, one 16-byte CAS): the stock update for the canonical controller, then `0xd95180(C_k, game time)` in
scope k for every seated slot. At stop+1 C_k is released inside scope k (ship slot 1075, `0x7e1f10`) and the call site
restored. The local client's own input never enters a scope: slot k's input is client k's recorded stream.

Fixed per slot (identical on every client): LOCAL = controls started (`0x2f4b7e0` = 1), no deactivation share,
contexts requested (`0x2f4b829` = 1); DEVICE starts zeroed; SIM starts as a copy of the canonical block, then the stock
bind resets it.

Not per slot at first (measured): getters other than 6/7/10 called outside the scope, the engine cockpit factor and the
camera ship filter ("the player's ship" is slot 1's), weapons and aim, the MD activities. Later modules took them on.

Other modules patch their own calls inside UniverseFrameUpdate (boot hold `0x9fe093`, region camera
`0x9fe2e0/0x9fe337`, body order `0x9fe427`, camera anchor `0x9fe573`), so the pins cover the call site's neighbourhood
only; the image test still hashes the whole function.

## 1 Nov: slot 1's deleted controller

The canonical controller is read only while it is X4's live one (`0x9fc550` now). X4 deletes slot 1's
PlayerController with its ship (the eject) and when slot 1 stands up (`0x716e20 -> 0x70e0f0`). A slot 2 replay three
ticks after slot 1's get-up called through the deleted controller's vtable (NULL).

## 4 Nov: joins inside the window

The shared runtime ID head is noted around each step that builds P_k (construct, seat, body connect). With runtime IDs
in set mode the head is a plain counter on the allocating thread, so [before, after) are the slots that step allocated,
identical on every client; a joiner replays them (pilot_join). A joiner's loaded ship already has the PlayerController
X4's loader made from the saved movement element; the seat adopts it instead of take() making one.

## 9 Nov: hot-join seats (first stores, live pose)

- native_gate_pilot_first_stores: a seat's store starts as its first store, SIM copied from the canonical block at
  the slot's first seat. An absent slot's first seat is its late one, at H-1, where each client copies its own
  canonical block: a joiner's came from its load and catch-up, and slot 2's authority answered 0 on the session and 1
  on the joiner from the seat on. Routes 6/7/10 then sent the joiner's transform readers to the Agent base and its lazy
  pathing refresh (pose one step behind). With the option every client takes an absent slot's first store in the
  take's seat pass, and the saver carries them to the joiner.
- The second half: the take's bank reset `0xd84c20` sets the slot's flight control from this client's own input object
  (`[[0x6cf1560]+0xce0] != 0` at `0xd84d9c..0xd84da9`). With the option that byte holds the slot's own flight control
  for the take and comes back after it, so a seat starts the same on every client.
- native_gate_pilot_seat_live_pose: the take (`0x4ed040 -> 0x4500a0 -> 0xd83550 -> 0xea4a00 -> 0xea8cf0`) reads the
  ship's pose through `0x3df3f0`, which answers from the ship's view cache (`+0xe0 + view*0x80`) when that view's
  parent is the reference. A joiner renders no frames in its catch-up, so its read fell through to the live transform
  and its lazy refresh (nav stamp `+0xc0/+0xc8` one step apart, the cached pose 8 m apart). The option clears both
  view parents around the take, so every client takes the live path.

## 11 Nov: the ship's pilot post

X4 asks a ship for its pilot from the ship's side: Controllable::GetPilot (`0x44f940`, ship slot 1071) reads the
ship's post table (`+0x418`, 16-byte entries by post index `post+0x1b0`, the entity at +8): the pilot post first, then
the aipilot post (`0x38f4d00`, the hull's NPC). GetControlEntity (`0x44d680`) takes an entry when the entity is class
0x2c, its vector `+0x308` names the ship at that index and its vfunc `0x1c50(1)` says yes. The seat gave P_k only its
own half, so the ship answered its NPC or nobody, and move.autopilot refused every player 2..N ("not piloting this
ship"). Inside slot k's scope only, ship k's pilot-post entry now holds P_k; outside every scope the table is as X4
left it (saves, the join package, destruction and the NPC see no change).

## 12 Nov: the take's flight control flag; the lookup site

- The bank reset sets the flight control `0x2f4b828` from THIS client's input object (`mov rax,[input]`,
  `cmp byte [rax+0xce0],dl`, `setne [0x2f4b828]` at `0xd84d9c`). Takes made by this module hold that byte; takes X4
  makes for its own player (a seat click, the suit's seat, a docking's seat) did not, and a seat click of slot 1
  parted the clients one tick later (client 1's object said 0, client 2's said 1). The three instructions are now
  jumped over while the slots' call site is re-pointed: the flight control keeps the slot's replayed state.
- At every seat after the first, too: once a player can be on foot or in a menu while another takes a seat, the
  clients' input objects differ by design; a slot's sit-down gave its new controller this client's flight control and
  its ship crept on one client only.
- X4 skips its own player's update (`0x9fe2b4`) when its player has no PlayerController (slot 1 on foot, in a
  transition, dead), and with it the re-pointed call. The slots' updates then ran a frame late from the next pass:
  slot 2's ship lost its thrust and coasted (120 m against 178 m on the two clients) from the tick slot 1 stood up.
  So the lookup just before (`0x9fe2a9`: call `0x9fc550`, always executed) is re-pointed too; when it answers nothing
  the slots' updates run right there with the frame's time.

## 14 Nov: HUD flight control events

The stock crosshair script shows its reticle, speed bars and hull/shield bars on the Lua event flightControlStarted and
takes them down on flightControlStopped. Those come from two UI listeners (XAnark ...FlightControlStarted /
...Stopped EventInterface) of U::FlightControlStartedEvent / StoppedEvent, which X4 posts on the player whose flight
control changed (`0x70eb10` / `0x70ec00`). The listeners are registered by the source's ID, taken from the singleton
when the UI loaded: slot 1's player on every client. So every client's crosshair followed slot 1. Each event class
hands itself to one listener through its vtable's slot `+0x10` (`0x9b7060` / `0x9b7100`: the listener's typed handler,
vtable `+0xa50` / `+0xa58`). Both slots are re-pointed: UI listeners are noted, slot 1's event does not reach them on a
client of slot 2..N, and at this client's own slot's replayed SPACE edge the noted listeners get their own typed handler
called. Also, live 14 Nov: an access violation under `0xd95180` on both clients when X4 had ended a seat earlier in the
frame; the update now skips a seat whose ship no longer holds its controller.

## 15 Nov: held pilot post (experiment, off)

native_gate_pilot_slots_post = 'held' keeps the entry for as long as slot k sits at its controls: the weapon, boost,
kill, repair and collect paths post their "the player did it" event on what GetControlEntity answers (`0x4e62b0 ->
0x4e6379` for a weapon), which for slot k's ship was nobody, so slot k's missions never heard them.

## 16 Nov: docking

- X4 gives a docking ship its docking controller (`0x540530` builds a U::DockMovementController and hands it to
  `0x745e00` with "delete the old one"). For a slot's ship the old one is C_k, deleted through U::PlayerController's
  destructor `0xd84730` (deleting form `0xd839c0`) in the middle of the simulation and outside every scope: what the
  destructor does to the player's side (flight bank, input contexts, the camera's head controller) would hit slot 1's.
  The destructor's entry is hooked: for a seated slot's controller it runs inside that slot's scope, and the seat
  becomes 'docked' (seated for the scope, no controller), confirmed at the next pass by the ship's movement controller.
- Slots 51/52/53 (`0xd8dd00` dock state changed, `0xd8dc60` how the ship docks, `0xd8dbc0` the reference object) read
  the player's flight bank (`0x2f4b7d8` autopilot target, `0x2f4b828` flight control), which outside a scope is slot
  1's. Whether a slot's ship docked depended on what player 1 was doing: with player 1 parked, player 2's ship flew to
  its pad and hung there. They now run inside slot k's scope.

## 24 Nov

- A why that ends in "_leave" names the failed check ("drive_leave:parent"): a stop with 'drive_leave' alone had to
  be read out of the decompiled game.
- The seat's end: a P_k that X4 holds in its parent's child table (X4 connected it) keeps its parent. Writing `+0x70`
  = NULL behind X4's back left a Player in a child list with no parent, and both clients crashed 30 s later in the
  camera code (`0x3de6aa`). The child table is `+0xa8` (buckets of 0x20 bytes, filled by `0x3d7010 -> 0x9979f0`,
  walked by KillRecursive).
- The suit's way into any ship seats untaken (on foot where X4 puts it, never a take).

## 25 Nov: docked seats

Every seat of a slot in a ship that is docked or stored is the docked seat (no take; the controls are taken at its
undocking). A continue from a save made at a dock stopped both clients at the window's first seat with 161
take_controller: X4 makes no controller for a docked ship's take. A docked seat at its controls also holds the pilot
post, so the ship's cover goes to the player through it.

## 27-28 Nov: calls from inside another slot's scope (stop 161)

When a ship enters a highway as traffic (`0x5f0320`, from Highway slots 129 / 701), a HighwayShipController (vtable
`0x2c3f090`, the old controller kept at `+0x80`) is set over the ship's controller (`0x745e00`, no delete); the setter
calls the new controller's slot 35, which hands it on to the kept one (`0xda1870`), and its slots 33/34 forward the
upkeep and environment to it. Stop 161 itself was the slot ship's resolve (the highway's controller in front of its own:
fixed by pilot_inputs' 'highway' resolve); 'owner_scope' came after it in the same tick. Now, on the frame thread inside
slot j's scope, a call for slot k leaves j, enters k, makes the call, leaves k and enters j again (slot_switches=). A
later 4-client run rode a slot ship on a highway for the rest of the run in sync.

## 2-6 Dec

- 2 Dec: a slot's controller vtable copy maps back to the running build's vtable (hotfix and 9.00 images).
- 3 Dec: slot 22 (`0xd8cf10`, a contact of the controller's ship): X4's contact pass (`0x9fe48b -> 0xba600 ->
  0xbfb00`, after slot 23 at `0xbfc54`) asks the ship's controller for its answer. PlayerController's answer is X4's
  own player's: for a hard enough contact the universe player's ship (`0x9f7a40`) gets `0x6d8660`, `0x6d8960` and the
  travel disrupt `0x6d9600` at `0xd8d570`, which stops the player's travel. Player 2's ship bumping its target ended
  player 1's travel in another cluster, and player 2's own travel was never disrupted. It now runs in slot k's scope.
- 5 Dec: control positions by name: X4's table at `0x6cf1600`, a vector at `+0x40..+0x48` of 32-byte strings (`+0x10`
  length, `+0x18` capacity; from 16 on a pointer at +0); a position is its index (GetPlayerCurrentControlGroup
  `0x1a4310` reads `names[player+0x6ab8]`). A continued session's slot saved at a secondary post takes its first seat
  there, untaken.
- 6 Dec: a continue puts every player 2..N where it was saved, on foot or in its suit (pilot_start); a post aboard
  another ship of the slot's faction.

## 24 Dec: the exit check of a player without a seat (stop 164, `leave=parent`)

A player's report of 23 Dec: player 2 died in the spacesuit at step 62,385; 141 steps later, still dead, a menu on
their PC sent a mission click, and every client stopped with 164, `UI replay: mpp_leave`. The STOP row read
`leave=2440/parent/2/0/121624fc`: P_k's parent was 0, the record still named the old suit's room.

- When a seat ends, `unseat_player` itself takes P_k's parent off and gives P_k its own vector back. `release` leaves
  the record's `room` as it was (`retire` clears it). The exit check measured this P_k against the seat it no longer
  had: 'parent' after a release, 'vector' after a retire. So every scope of a dead player failed its exit: 2,440 times
  in that game. Script frames only count it; a replayed mission call turns it into a stop, an inventory change of the
  build menu too (`ui_build_inventory_scope`), a wrapped call into a failed session.
- Now a P_k with no seat, no parent and its own vector passes the exit check and is counted (`leave_seatless=` behind
  `unseat_kept=`). Every other check stays, also for it: singleton, reentry, store, bank, hash. A P_k without a seat
  that hangs under something, or still has the record's vector, fails as before.
- The record's `room` is left alone: `pilot_travel` and the death's place compare it with P_k's parent and take the
  difference as 'no place'.
- A dead player's mission click is not run at all (`<Export>:dead`, answer 0, on every client alike): the mission's
  scripts would read a player without a ship and a zone. StopBriefing still runs, so an open briefing can close.

The clicks that need the person ask one place first (`run` in native_gate_ui_replay_core.lua, by `gate.pilot_slot_dead`):
from the death to the respawn a player begins no talk and takes no offer; the row ends in `:dead`, on every PC the same.
Orders, trades, crew, buildings, map and votes stay theirs: a dead player still leads their company.

## The registry diagnostic (gate.pilot_slots_registry)

Written for the personal missions design (reports/LOCKSTEP-UI-MISSIONS-20261101.txt, section 4a). MD keeps "the
player" as a runtime ID (`$P = player.entity`) and resolves it with the component registry's Find(map, id, 4), so slot
k's player P_k can be the player of slot k's cue trees only if the registry answers P_k's ID with P_k. The call reads
the registry map's global and calls Find for each constructed P_k's ID (`+8`). It runs on the UI thread only (the
probe's tick, `native_gate_pilot_slots_registry`), never in the tests: the stubbed factory's players are in no
registry. Its Lua function moved out of `core/gate.c` into the module's Lua file on 8 Dec.

## X4's mechanisms the module relies on (moved from the source comments, 8 Dec)

- The seat's room: a camera anchored on P_k and the walks only need ship k as P_k's first class 0x70 ancestor, so a
  ship without a cockpit room (`+0x410`, class 0x19) seats P_k on the ship itself (roomless).
- The player side of a seat is what `0x716670` does for the pilot position, without the connection, Gravidar, HUD and
  menus: the control position (`+0x6ab8`), the assist taken from slot 1's player (`+0x6aac`, the same on every client),
  no activity (`+0x6ab4`), no soft target (`+0x6dd0`), and `+0x6e20` cleared.
- Routes 6/7/10: outside scope k the route is the Agent base (`0xea5a70` / `0xea6280` / `0xea66c0`) or the
  PlayerController branch: a copy of the stock prologue without the global test (`cmp [0x2f4b7d8],0` and its jne),
  continuing where flight control 1 goes (`0xd8a6ee` / `0xd8b45a` / `0xd8b7e4`: the `+0xd1` test, then the
  controller's own state). The branch's bytes are checked against the image at arming.
- Per frame, in path_release after slot 1's replay, scope k replays slot k's events of the tick (pilot_stock's slot
  replay: SPACE through the simulation half of `0xd88710`, the rest through the stock handlers). In the tree phase
  C_k's upkeep (slot 33) runs in scope k through the vtable copy.
- Slots 49, 50, 14, 23 are pure reads of slot state; scripts reach slot 49 (EvaluateComponentProperty -> `0x6d9b60`)
  and the Agent parameters reach it too (`0xea1e80`).
- The docking's questions: X4's docking code (`0x7d0de0` and the dock's own steps) calls slot 51 (`0xd8dd00`, the
  dock's state for this ship changed; state 6 with no autopilot: `0xea1bb0`), slot 52 (`0xd8dc60`, how the ship docks:
  2, 5 or 6 by the autopilot target `0x2f4b7d8`, the flight control byte `0x2f4b828` and the docking options) and slot
  53 (`0xd8dbc0`, the reference object while it docks, `+0x19390`).
- The contact pass (`0x9fe48b -> 0xba600 -> 0xbfb00`, after slot 23's yes at `0xbfc54`) hands slot 22 an out block at
  r8 (the two vectors `0xbfc86` writes back to the contact). Its answer reads the flight bank and slot 49; for a hard
  contact the universe player's ship gets `0x6d8660`, `0x6d8960` and the travel disrupt `0x6d9600` at `0xd8d570`
  (pilot_travel's site 10), which ends that player's travel. Inside scope k that player is P_k.
- The lookup site: what `0xd95180` hands to the ship is taken by the frame's movement right after `0x9fe2d7`. An update
  at the next pass feeds a frame that has already used the old values, with the presenting client's frame order on
  top: the clock (TLS `+0x300`) and slot 2's smoothed throttle were bit for bit the same on both clients, yet its ship
  coasted differently. Hence the updates run at the lookup when X4 skips its own.
- The stored input bank `0x2f4b750..0x2f4b7a0` holds floats only (yaw, pitch, roll, the smoothed throttle at
  `0x2f4b764`, the strafe axes): its FNV (status u<k>=) is comparable between clients.
- The global part of `0xd8dd50` as bits (status s<k>= parts): 1 autopilot, 2 flight control, 4 assist, 8 highway.
- HUD events: a noted listener's typed handler only queues the Anark event from the listener's own fields; a listener
  noted later gets the state its slot is in; a listener whose vtable is no longer the UI's (a UI reload) is dropped.
- The PlayerController destructor (`0xd84730`) has one caller, its deleting form `0xd839c0`; the docking reaches it from
  the ship's set-movement-controller `0x745e00` (`0x745fd9`). The hook's trampoline holds the destructor's first
  instruction (`mov [rsp+0x10],rbx`, 5 bytes) on the slots' near page and jumps on at `+5`.
- The child table walked by pslot_listed: `+0xa8` holds {_, buckets begin `+8`, end `+0x10`}, buckets of 0x20 bytes
  {begin, end, ..} of child pointers.
- Control position names: each 32-byte string has its length at `+0x10` and its capacity at `+0x18`; from a capacity
  of 16 on, its text is behind a pointer at `+0`. GetPlayerCurrentControlGroup (`0x1a4310`) reads
  `names[player +0x6ab8]`.
- A continued session's start post comes from the save's SAVE_SLOT row (post=) through gate.pilot_slot_start_post.

## 24 Dec: the upkeep of a ship X4 does not move here

X4 calls a controller's upkeep (entry 33) from the ship's Move, so from the object pass. With dynamic sector loading a PC's
object pass has no ship of a player who is elsewhere, and only `0xd95180` (the hand step, called for every seated slot)
ran for it. The upkeep smooths the pilot's throttle setting (`0x2f4b760`) into the engines' throttle (`0x2f4b764`); without
it the hand step flew with the throttle of the last step both players were together: 0, or full for ever.

- `far_upkeep.rs`: right before the hand step, in the slot's scope (player 1's on the other PCs: outside every scope), the
  upkeep runs when X4 did not run it in this step. Entry 33 notes the step for slots 2..N, nav_player for player 1.
- Only by hand (X4's own test, in the pilot's scope). On autopilot the upkeep gives the path pass orders; behind the swap
  of the path banks they would come one step later than on the pilot's PC, and that copy flies right without it.
- Read, 9.00: by hand nothing between the ship's Move and the hand step reads what the upkeep writes, so it is the same
  there. It may draw from the thread's random word (a sound, 0x14e94f0); on the pilot's PC that is under the ship's own key,
  here the word is given back.
- Status `far_upkeep=<player 1>/<the others>/<of these drew>/<microseconds in all>`; `X4MP_FAR_UPKEEP=0` leaves it out.
- Not covered: the boost's drain and its end at an empty shield (also in the ship's Move); the C twin of the Linux gate.

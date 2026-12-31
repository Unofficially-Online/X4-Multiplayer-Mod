# Pilot death: history

What was found, and why the code is the way it is. The module: `src/native/engine/players/slots/pilot_death.h`, its
parts in `players/slots/pilot_death/`. It grew from a slot ship's death into the home of every "X4 does this for its
one player only" fix of a slot's player: the suit, the airlock, MD's events, the scripts nobody owns, the ship
computer, the autopilot bar. Newest last within each topic.

## What X4 does when its player's ship dies (X4 9.00)

A hull reaching zero runs U::Destructible::vfunc150 `0x518210`. If the object is the one the singleton player occupies
and it is no spacesuit, and the player's emergency eject is active (`0x710a90`: Player `+0x6a90`, set by the
constructor and the save, and the user option "emergencyeject", default on), `0x70efd0(player, 1, 1, 1, 1)` builds a
spacesuit next to the ship with minimum hull 100 %, and Player::TeleportTo `0x7154b0` puts the player in it at once
(its event, vfunc76 `0x7052f0`, also deletes the old controller). Then, always, Kill `0x3e51b0` posts a deferred
KillEvent and KillRecursive `0x3e5240` takes the ship and everything below it. A player still aboard then gets
U::Player::vfunc9 `0x7046e0` ("Game Over - Player has been killed by"), which calls the game over `0x5c3660`: flag
`0x400` of `0x6adf9fc` (IsGameOver, read by some 60 functions), SETA off, GameOverEvents for U::Galaxy::vfunc6
`0x5c3d20`, the "showGameOver" UI event (CUIController::vfunc89 `0xb3d3e0`) and the menu with the load prompt. So in a
stock session a ship's death is the eject; the game over needs a player who dies with what it sits in. A later
teleport away from a suit kills the suit (vfunc76).

### 27 Dec: a script's destroy order leaves the hull whole (stop 161)

MEASURED (md-0295ze-suit-e, md-0295ze-suit-h-b; two test games, both PCs alike): the mission director's
`destroy_object` on the ship player 2 steered, and in the other game on the suit they floated in, ended the session for
everybody in that step: 161 controller_lost. The hull never was at zero and the registry still knew the ship, so the two
questions "is it dying" (`pdeath_dying`, `pslot_ship_dying`) said no, and the seat check found X4's controller gone.

READING: X4's own stories hold that order for the player's ship once (the Paranid story's last chapter) and once in a
Timelines scenario.

Now both questions ask the life byte too (Component `+0xd3`: 1 dying, 2 dead): not 0 is dying, whatever the hull says.
The death then goes its usual way, seat or suit. NOT MEASURED when this was written: a game with it.

## Slot 1 and slots 2..N

Slot 1 is X4's own player: the eject runs inside the simulation on every client in the same tick, so its dead state is
X4's own (the player floats in a suit, HUD and camera are X4's). The stop used to be only the stock controller going
away with the ship (155). The user option is refused when off: a client without the eject would keep a dead player.
A player killed in any other way never reaches the game over: the guard re-points the call in vfunc9 while the session
runs and stops with player_killed (163), no flag, no menu, no save touched.

A slot k's player P_k is in no child list, so the kill does not touch it, and the eject is never reached for it (the
singleton's ship is what vfunc150 compares). Its seat ends: released in its scope while the ship is still whole (the
stock eject's order: release, then the kill arrives), else the controller stays with the dying ship under its vtable
copy, its scoped entries doing nothing. Client k presents slot 1's view meanwhile.

The slot state, on every client from the pass of the first tick that sees it (the hull is simulation state): no
record of the slot is applied, each is still consumed and its hash stays in the declared state, flight control goes
off once as the stock callback would have turned it off, the guns are given up. A controller change whose cause is not
the slot's own ship dying still stops with 155. The dead mask is part of the declared state.

A hot-joining slot is absent until it is seated: its ship is nobody's until then. A ship lost before the seat makes the
slot come in as one whose ship was just destroyed: dead at its first step, no suit, the new ship asked for in that step
(`pslot_absent_lost_mask`); without the respawn it stops (161, absent_ship_lost).

25 Dec: a quiet world, player 2 loading; raiders destroyed player 1's ship and then the parked one of player 2. 1,700 steps
later the late seat stopped the session on the host (161, take_controller). X4 keeps a destroyed ship registered as a wreck for
about 30 minutes, with its ID, its place and its hull's owner, so the slot still resolved and only a ship that was gone
counted as lost. The late seat now asks the ship too: its state (`+0x68`, 0 = operational, what X4's IsComponentWrecked and
IsComponentOperational read) and its life (`+0xd3`). Both are simulation state, the same on the session and on the joiner.
Status `late_lost=N` (slots) and the PILOT_DEATH row `die:K,respawn:K,create:K` in the step of the handover.
Not covered: a parked ship somebody boarded and took (its player sits in it, whoever owns it).

## The death suit and the respawn

X4's way to a suit (`0x70efd0`) ends in TeleportTo, whose event runs on a player outside any scope. The seat needs
none of it: MD builds a spacesuit of the player's macro (create_ship, minimum hull as the eject's) and P_k takes it
with the seat's own take in its scope (U::SpaceSuit keeps Ship's slots 1074 and 1075). Seated a few ticks after the
death (the MD answer came in MD's own frame in the respawn runs); the next seat releases it and kills it with reason
13, as vfunc76 does with the player's old suit.

The respawn: at dead + delay the probe raises the UI event, MD builds a ship of the slot's macro at its start (X4's
create_ship, and for slot 1 X4's teleport_player), on every client in the same frame. At create + 15 ticks (past the
identity's fold lag of 10: the MD answer is back by then) every client takes the slot back. Slot 1's controller and
ship are latched again and what its last records left held is released; slot k is seated as at the start. An input
held across the death has to be pressed again.

## On foot

Who is aboard decides, from simulation state on every client:
- seated: a death as above. Slot 1 leaving with X4's stand-up still pending: the eject took the player, the GET_UP is
  void. Slot k's body leaves the room before the seat ends.
- off seat: slot 1 with no PlayerController after a GET_UP, or slot k walking. The ship's loss is an asset's, not a
  death: no eject, no suit, deaths unchanged. Slot k walked in the seat room's frame, which goes with the ship: its
  walk ends, the seat's pointers go back, and it waits stranded until a respawn seats it in a new ship.
- killed: X4 killing its player on foot reaches the game over, so the guard stops the session (163). Our own take-off
  of a body never reaches it: X4's parent change kills an unheld Player left without a parent, so P_k is held for that
  call (pilot_foot_body). A live run once stopped with 163 in the teardown before that.

## The cause of a slot's death, for the chat's death lines

Kill `0x3e51b0` builds the KillEvent with X4's kill method at `+0x18` and the killer's runtime ID at `+0x20` and posts
it deferred; its dispatch `0x9a26a0` resolves the ID through the component registry (`0xced70`; none when the killer is
gone by then) and calls the ship's listener (slot 8 of every ship class; death.h's listener calls this module's note).
Kill methods are indexes into X4's name table: 0 unknown, 2 collided, 6 area damage, 8 bullet, 10 missile, 13 removed,
14 self-destructed, 15 suffocated. X4 delivers deferred events on the UI thread in the step's order, the same on every
client; the note only reads.

## 13-15 Nov: X4's entry of a suited player

`0x710390(player, suit, room, ..)` is X4's "this suited player goes into that ship now". It is called by the dock
core's spacesuit branch (`0x730ff0` at `0x7313e6`: the dock key at an entry) and by `0x731560` (at `0x7315d5`), which
U::Player's own update `0x7113e0` runs for every player object every frame: after a dock request it waits for the
suit to reach the ship. P_k is such an object, so X4 decided the arrival and moved P_k out of the suit as it moves its
own player: the suit's PlayerController deleted, P_k standing in the ship. The slot's seat still pointed at that
controller, and on 14 Nov both clients crashed in the slots' update of the same frame (controller `+0x40` null). X4's
decision is kept, its move is not run for a slot's player: both call sites are re-pointed and a call for P_k is noted.

When X4 names no room, the target is the suit's connection 14 (connections at suit `+0xc0`, found by `0x4a76a0` with
X4's own flags byte and filter), its component (`+0x20`, `+0x18`), and from that component's parent on its first
ancestor of class `0x6f`.

Until 13 Nov this module took a suited slot's dock keys for itself and seated the slot in its ship from up to 1000 m
away, and on GET_UP too, which the game never does. Since then the way back is X4's own: in the plain game a suited
player targets a ship and gives the dock key or the dock request; the dock core sees a spacesuit (class `0x60`), walks
the target's entries, takes the one the interactables list holds in reach (`0x73aeb0`, state 4) and docks the suit
there (`0x710390 -> 0x4a76a0`); X4 then puts the player inside and removes the suit. GET_UP in the suit is void.

On 12 Nov the home key killed the suit while P_k's body was connected in the suit's cockpit room (a spacesuit has
one): X4 killed the slot's player with its suit and never came out of the teardown, both clients spinning in one tick.
The body now leaves the suit first.

24 Nov: where the teleport module's board is on, X4's entry does run for a suited slot's player, inside slot k's scope
(the one it is called in, or opened for the call; with another slot's scope open, X4 asks again the next frame). Then
X4's fade shows on client k only, and the event of its TeleportTo is the teleport module's to take; X4's own handler
never reaches P_k. With the ship it left gone the entry does not run (counted). X4 also lets a suit into another ship
of the player faction, such as one just claimed with the suit's repair laser (shoot a friendly ship until its pilot
bails, claim it, go aboard, fly it): the slot is seated in that ship (aboard), where X4 would stand its own player on
foot and let it walk to the seat. Another slot's ship is no way in: two players at one ship's controls are none of
X4's.

## 14 Nov: the screen fade of a suit exit and a ship entry

The eject (at `0x7100ae`) and the suited entry (at `0x71050d`) start the screen's fade through `0xfa7330`, the
routine behind FadeScreen2: it only sets the renderer's fade state and answers its address. The action is replayed on
every client, so every screen went black when one player left its ship. The two call sites each straddle a 16-byte
block, so the routine's entry is hooked and callers are told apart by the return address: from those sites the fade
runs only on the client whose own slot the action runs for. A third caller came later: U::Player's update at
`0x713c3f`, X4's move of a player on foot out of a place no character may stand (a connection tagged
trigger_invalid_character_position) to its ship's bridge transporter.

## 15 Nov: a flying slot's reference frame while X4's player is on foot

A PlayerController with a reference object (`+0x19390`, set while it docks) refreshes its frame offsets in `0xd9b250`,
which walks up from the environment zone (image `0x6b661e8`, one of the slot bank's regions) without a test for none.
X4 calls it from the controller's pose query (`0xd8d096`) outside every scope, where the zone is X4's own player's:
none while that player is on foot. In a scripted two-client run slot k's suit docked at its ship while slot 1 stood in
its own, and both clients faulted at `0xd9b279` in the same tick. The entry is hooked: for slot k's controller outside
its scope the zone is slot k's own stored one for the call.

## 15 Nov: X4's entry check never ran with slot 1 on foot

U::Player's update asks every frame whether its ship is docked and has arrived (`0x7ced40`: the dock, state `+0x368`
not 6; `0x7d1c70`), then runs `0x731560`. That part sits behind one test of the flight control byte (`0x712160`:
image `0x2f4b828`), which outside the scopes is X4's own player's. With slot 1 on foot a slot's suit docked and stayed
outside (scripted, 2 m from the ship after 900 ticks; the same by hand). While that byte is off the pass asks the same
three routines for every slot in its suit.

## 15 Nov: slot 1's vehicle changes that are no death

X4's own player leaves through an airlock (U::CycleAirlockAction, the AirlockCycledEvent handler `0x773340` and the
eject): a PlayerController on another ship than slot 1's, which the walking pass took for a stop. With an applied
airlock action behind it (a window of 1800 ticks) the pass adopts the suit as slot 1's ship. On 13 Nov, with two
people, both gates stopped with stock_controller_changed at the tick the player arrived: X4 takes the player out of
the suit first and removes the suit after (the player stood inside 19 ticks after the dock request, the suit still
whole). So the sign of the way back is the player off the suit's controls while it lives, the suit whole or not.

Until 15 Nov the life was asked of the object the PlayerController holds, which is none exactly when the controller
is: the dock-in stopped both gates 26 ticks after the dock request. The first form also left slot 1 without a ship
after the entry: the slot's viewpoint stayed the removed suit, the ship around X4's player lost its walk mesh and
interior within a few seconds, client 1 showed open space and the walking keys moved nothing. The ship is now the
player's first ancestor of the ship class (`0x70`), asked for a window after the suit was left.

A session from a save in which X4's player is out in its own suit starts with slot 1 in that suit, as after an eject;
without this the pass took the suit for a changed controller and stopped the session.

## 15 Nov: MD's object and room events for a slot's player

When X4 moves its own player into another ship or room, the parent change (Player vfunc `0x1380 -> 0x553660`) posts
U::ChangedObjectEvent and U::ChangedRoomEvent on the player (0x28 bytes, old ID `+0x18`, new `+0x20`). A slot's
player goes into its suit and home through the seat's pointers, so MD heard nothing: in a playtest the cadet story's
repair chapter never closed, because its dialogue starts from event_object_changed_room on player.entity. The pass
now posts the same two events on P_k through X4's deferred post.

The audit of the same day named three more that only X4's own player got: U::ControlStartedEvent and
ControlStoppedEvent (`0x70dc50` at `0x70e062`, `0x70e0f0` at `0x70e504`; object ID `+0x18`, its class from vtable
`+0x11d0` at `+0x20`; 53 uses in the stock scripts) and U::TeleportSuccessfulEvent (`0x7052f0` at `0x705918`; room left
`+0x18`, reached `+0x20`, flag `+0x28`; 36 uses). A first form posted them deferred and was never heard (twelve posts,
no row): MD's event_player_* kind takes them only while their source is the universe's player, which at X4's event
phase is slot 1's. They are posted with immediate dispatch inside slot k's scope.

X4's own player hears, in this order: at a stand-up, control stopped (the ship); into the suit, the teleport (into the
suit's room) and then control started (the suit); back, the teleport (into the ship's room) and then control stopped
(the suit). A slot's player gets the same at the gate's own steps (the stand-up and sit-down of the foot slots, the
suit, the way home), and control started (the ship) at its arrival, which is the pilot seat here.

## 15-17 Nov: scripts nobody owns hear every player

A script that belongs to no player (plots, story activators, statistics, managers, "the player entered sector X")
registered its player listeners at the game's start, on player 1's object. In a live session player 1's object
carried listeners for 92 event types, 41 cues on its sector change alone; a slot's player had only its own missions'.
Only player 1 could open a data vault, start a story by flying somewhere or count a kill. An event of slot k's player
that the gate delivers inside slot k's scope is now also handed to player 1's listeners of that type, as X4's delivery
`0x99c470` does (lookup `0x999ae0`, listener pointers at `+8..+0x10`, each still registered by `0x999dc0` gets
vtable[4]). Limits: MD cues owned by no slot only; not a plot the others run copies of; not a notice about a library
that is slot k's faction's alone; inside slot k's scope.

Each cue is called twice, once per form a condition has: an object condition holds player 1's object, a player
condition takes the universe's player (slot k's in this scope). On 17 Nov a UI ping ran a cue twice; events MD takes
from any source (UI triggered, the owned-attack event, the travel drive's events, seen live on 25 Nov as "Travel Mode
charging" twice for player 2) are handed over once.

X4's own deferred posts on a slot's player (its target change: `0xaecb60` posts U::PlayerChangedTargetEvent while the
slot's replayed input runs in its scope) are due at X4's event phase, outside every scope, and the scripts dropped them
the same way: the audit found changed_target for slot 1 only. A due event whose source is a seated slot's player is
delivered inside that slot's scope; the event order's delivery asks this module. A scope that cannot be opened there
(another one open, another thread) delivers it as before, counted.

17 Nov: a due event whose scope was already open (a menu's UI event replayed for slot k) answered "no scope", and the
shared scripts never heard it. The answer is now the slot with a minus sign.

17 Nov: an event of a slot's player that nobody on that player listens for never reaches the delivery: X4's
ProcessDueEvents `0x99bb50` asks for the source's listeners at `0x99bcf6` and drops the event when there are none. A
ping from player 2's client reached the shared script only while player 2 had a mission that listened for UI events.
That lookup answers a non-empty entry with nothing behind it for a seated slot's player when player 1's object has
listeners of the type.

## 4 Dec: what a forwarded event starts is that player's (shared chains)

The trigger audit found such a step bound to player 1: an approach handler started by player 2's event watched player
1's distance; a poll read player 1's sector. The call's frame is now slot k's, and so is what it starts (root
instances, static cues it makes fire, their later frames and polls).

The scripts a place event is not handed to (one player space, or state of one client) still hear the other events,
but what those events start there is not claimed for slot k.

## What a slot's ship did (notices)

Six of X4's notices have one shape: the event is posted on the actor, then `0x9f9250` is asked for the object the
universe's player controls and, when that is the actor, the same event is posted on the universe's player (MD's
event_player_* form: the trigger of the kill, repair, collect and bomb missions). Outside every scope that player is
player 1, so what slot k's ship or suit did told nobody. The actor's post is answered: X4's post runs unchanged and,
when the actor is slot k's ship, an event with the same fields is dispatched on P_k inside its scope. The repaired
notice's posts lie across two 16-byte blocks, so its event constructor's call is answered instead, with the actor the
block holds in rbx.

The six: a kill (U::KilledComponentEvent: the kill method at `+0x18`, the killed ID at `+0x20`), a signal leak repaired
(U::SignalLeakRepairedEvent: the leak's ID, its parent's ID or 0), a power-up and ammunition collected
(U::CollectedPowerUpEvent, no fields; U::CollectedAmmoEvent), a repair (U::DestructibleRepairedEvent: the repaired ID
and a second ID) and a bomb defused (U::BombDefusedEvent). In the kill notice the call of `0x9f9250` itself lies across
two blocks, so the actor's post is the one answered there too.

## A player's scan and unlock

U::Player's update runs `0x71cf10(player, 0)` at `0x7118ec` for every player object: the progress of a signal leak
scan or a lock's unlock, with six immediate posts on that player (SignalUnlockStarted / Finished / Failed /
Impossible: the most used mission trigger of the stock scripts). For a slot's player it ran outside every scope, so its
missions never heard its unlocks. The entry jumps here (its one call crosses two 16-byte blocks) and runs inside the
slot's scope. Five of the six posts also go to the shared scripts (the data vault plot waited there with 28 cues); the
failed-unlock post at `0x71d90d` crosses two blocks.

## 24 Nov: the ship computer's autopilot lines

X4's ship computer speaks through md/notifications.xml BettyNotifications (event_object_signalled
object="player.computer"; line 920 on engaged, 921 on disengaged), a script nobody owns, listening on player 1's
computer. AutopilotStart `0x72bf20` and AutopilotStop `0x72bb10` signal the computer of the player they run for, and
slot k's autopilot is replayed in slot k's scope: the signal went to P_k's computer where nothing listens. Player 2's
autopilot gave no voice. Immediate posts are delivered at once (`0x99a3f0 -> 0x99c470`), never through the due batch.
Both posts now go first to player 1's computer's listeners nobody owns, in the object form, inside slot k's scope; the
line is voiced on client k only. The engaged post's call crosses a 16-byte block, so the two instructions before it
jump to a stub; the routines' entries are the UI replay's, so the pins start behind them.

During the call the forward's slot is k, so the notices' rule of the mission owners reads a frame whose event object is
player 1's computer as slot k's: the cue's speak by player.computer is voiced on client k, muted on the others, and its
sound is placed on client k. With the rule on, an event object that is a slot player's own computer reads as that
slot's too, so slot 1's own autopilot line is voiced on client 1 only. The replay runs on every client, so every client
decides alike.

## 28 Nov: hazard warning and click for players 2..N

Players 2..N got no hazard warning. U::Player::vfunc674 runs for every player object outside every scope; its hazard
check signals 'entering_hazardous_region' to that player's computer (posted at `0x711e5e`) and its atmosphere check
'entering_atmosphere' (`0x711bd4`); BettyNotifications speaks lines 708 and 704. Both posts are answered as the
autopilot's are. The hazard site lies inside the hazard check's pinned block, whose hash reads this patch as X4's
bytes. The cue's cooldowns are kept per player by the notifications patch.

The warning's click (region_radiation_01 every 0.25 to 2 s at `0x7120c5`, emitter from the universe's player's `+0x30`
interface) sounded at player 1's place for player k. While a slot's player's Move runs, the emitter is that player's.

## 28 Nov: the suit's start

Player 1 left the ship with some velocity, player 2 came out at rest (its suit is MD's, made at rest). The transporter
menu's "Use Spacesuit" (`0xef3bf0 -> 0x70efd0(player, 0, 1, 0, 0)` at `0xef3ca6`) takes the push way:
`0x4e7e50(ship, &pose, &velocity, 2.0, zone, time)` puts the pose at the ship's exit (ship slot `0x2280`), takes the
ship's velocity where it moves (slot `0x1580`, `0x3dc690`), and adds 2 m/s along the exit's third row. The suit gets a
U::LinearVelocityController of that pose and velocity through its slot 829. Measured live: player 1's suit 0/-2/0 m/s
for the whole first second. Slot k's suit now gets the same start at its seat.

## 3 Dec: a menu at a seat change ended another player's conversation

X4's seating of a player (`0x716670`, its helper `0x70dc50`, the player's vfunc at `0x705190` for a docked ship) opens
a menu by name through `0x8c82f0`: DockedMenu or TopLevelMenu. The seating is simulation; the menu is one process's
UI. On 16 Nov the dock menu of player 1's docking opened on every client, held another player's flight controls (with
"stop in menus") for 1000 ticks. The entry is hooked like the fade: the menu opens only on the seated slot's client.

On 3 Dec, at 150 ms, player 2 docked while player 1 hired in a conversation; X4 opened DockedMenu on client 2 alone,
and opening a menu first cancels a running conversation (`0x8c82f0 -> 0x8c85f0 -> CancelConversation 0x1179b10` when
`[0x38f0a68]` is set and the manager `[0x38f0a60]` is not idle, `+0x1a0 != 1`). Player 1's conversation ended on client
2 only and the clients parted at the conversation's mission state. With a conversation running, every client now
decides alike from its owner o and the seated slot k: o != k, no menu and no cancel; o == k, every client cancels and
client k opens the menu.

## 3-4 Dec: the autopilot bar and the hold on this client's flight input

In a three-player game pressing autopilot seemed to turn on the other players' autopilots, and player 2's ended at
once. AutopilotStart's `0xd9c920` sets the autopilot word and calls the UI controller's slot 84 (ShowUI infobar,
"Autopilot Activated"); AutopilotStop's `0xd9caa0` calls slot 17 (hideInfoBar). The replay runs every player's start
on every client, and the UI controller is each client's own, so every start showed the bar on every screen and every
stop hid it, also over a player's own running autopilot. The UI call is now made only when the bar is this client's
player's.

4 Dec: another player's autopilot also took this client's player's flight: its mouse steering went off (the player
pressed the mouse steering key again and again). With the flight control on, AutopilotStart calls the release
`0xd9c250` and AutopilotStop the take `0xd9c590`, and both write this client's own input object: `+0x9062` (the switch
of the player's flight input; mouse steering works only with it) and `+0x9064`. For another player's start or stop
both bytes are put back after X4's call.

## 6 Dec: the hand-over at the autopilot's stop

The take's second argument says whether the Agent flew the ship; with it X4 takes the Agent's flight model off and
gives the manual flight its place and velocity. AutopilotStop asks (`0xd8dd50`) only after it cleared the autopilot
word, so with the flight control on the answer is no and the autopilot's spline model stays on the Agent: the next
start takes its stale velocity. Live, a ship at 3,646 m/s went to 0 in one step (plain X4's own player the same, 2,703
to 0). The stop of an autopilot now hands over for every player; on a highway X4's answer stays.

## 24-25 Nov: a slot's player's place changes

MD's event_object_changed_sector / _zone / _cluster object="player.entity" (129 sector and 4 zone listeners in the
stock scripts: story activators, the Terran prelude, the notifications' "Entering system", world setups) come from
U::Object's parent change `0x6cdab0` (slot 624): it gathers the objects (class `0x49`) and entities (`0x2c`) of its
subtree from the children tables (`+0xa8`) and posts the three events (0x28 bytes, old `+0x18`, new `+0x20`)
immediately on each. Two things kept slot k's arrival from the shared scripts: their listeners are on player 1's
object, and P_k is in the room's children table only while its body is. Eight of the routine's posts are answered
(the self cluster post crosses a block, and no stock script listens for a player's cluster change).

25 Nov: md/notifications.xml ChangedSpace (the computer's "Entering <sector>") makes an instance whose sub-cue cancels
it at the player's next sector change. With the forward first, X4's own post on P_k then handed that sub-cue the very
event that had started it, and slot k's line was cancelled at once. The forward now comes after X4's post.

## 4-5 Dec: events X4 posts at once on a slot's player (shared kinds)

The trigger audit found four kinds that reached the shared scripts only when they were player 1's:
event_object_signalled on player.entity, event_inventory_added / _removed, and event_player_relation_changed. X4 posts
them immediately, so a post on P_k reached P_k's listeners alone. PostEvent's immediate path ends in one call
(`0x99a514 -> 0x99c740`); that call is answered for these kinds.

And event.object: MD's handler stores event.object = the source's ID in the cue, and an object condition
(Scripts::ObjectEventCondition, slot 3 = `0xc51c00`) passes only when event.object is the object it registered on:
player 1's. Every player's event showed event.object = player 1's entity. Once a cue's object condition passed on
player 1's object inside the forward, event.object becomes slot k's counterpart. This is a vtable-slot patch.

5 Dec: once the kinds' call was written into PostEvent, another module's pin over PostEvent refused ("why=post").
While the call is ours, other modules' pins read X4's original bytes there.

## 24 Nov-4 Dec: slots 2..N through the airlock

For slot k the way out is the death suit's: at the apply of slot k's captured airlock action the slot is marked
leaving, the probe has MD build a spacesuit at the ship, and a few ticks later every client ends the walk and seats P_k
in the suit as a respawn would. The ship it left is its home. A walking slot's dock key or dock request was a way out
too until 24 Nov (Shift+D on foot put player 2 into a spacesuit): since then UNDOCK on foot is X4's own (the teleport
module) and the suit is the transporter menu's.

24 Nov: an arrival without a room was home whatever ship took the suit; X4 let a suit into an NPC capital ship and the
client crashed. Only a ship of the slot's own faction counts as aboard, and never another slot's ship.

The suit's equipment: X4 builds its player's suit from the player's own wares (the inventory's "equipment"-tagged
wares and the suit macro's built-in connections) and restores the weapon groups the Player keeps for a suit
(`+0x6a58`, `+0x6a70`, active `+0x6a88`, `+0x6a8c`), then the bomb launchers' ammunition (the "bomb"-tagged wares,
the last chosen at `+0x6a38`). Until 4 Dec MD gave every such suit the repair laser alone: player 2 with a bomb launcher
and EMP bombs launched none. The gate now hands MD the same ware list X4's eject would use, and restores the groups and
the ammunition at the seat.

How the eject equips its player's suit (9.00): a ware map gets the inventory's wares tagged "equipment" (X4's static
filter, whose test reads the ware's tag bit 2) and one of each ware of the suit macro's built-in connections (an empty
connection reads a holder's macro); the loadout is made from that map with the player's faction, and the suit is
created with it. MD's generate_loadout with a ware table calls the same loadout routine, so the gate hands MD the same
list made by X4's own functions, with P_k's own suit macro. The group restore finds the suit's weapon of each macro in
the Player's two tables (`0x4d08a0`), puts it into its group (`0x4e54c0`) and activates the Player's active groups
where the suit's macro has that many (`0x4e4a70`); X4's later call that groups the weapons the tables left out is not
made, because MD's reset of the weapon groups did it for the suit already. The ammunition step walks the suit's
weapons and gives each bomb launcher the bomb the player chose last where it holds one and the launcher takes it, else
the first bomb of the inventory the launcher takes; none, and the launcher keeps its macro's bullet. The eject's
operands (the filter, the tag, the empty connection's holder, the walk's mask) are read from its own instructions,
which are pinned whole. The ware maps' storage goes back as the eject frees its own.

The suit's slot 2..N counter `pvehk_far` counted dock keys from too far away while this module took the keys for itself;
since 13 Nov it counts the dock keys a suited slot gives to X4's own handlers. `PVEHK_HOME_RANGE` (1000 m) is left
from that way and no longer read.

The suit's start for slots 2..N (since 17 Dec, the owner's report that the doors did not open): X4's eject, after
the push's controller, also asks the suit's path for its mode, queues no flight assist and the ship left as the
path's forced reference, then finds the ship's suit hatch through its child filter and lets the hatch admit the suit
and open with its door animation (a ship without one raises its own entry time by 5 s), and notes the ship left on a
suit with a body. The start had copied only the pose and the push, so the suit met the shut hatch one tick later
(0.1-0.2 m/s, the hull's inside in the mover's window) while X4's own player kept its 1.9 m/s. The start now runs
those steps too, by X4's own functions (pinned whole, the same in both builds), in the same pass on every client.
The seat then puts the slot's own controller on the suit as before (a first try that gave the eject's controller
again after the seat lost the slot's controller: stop 161 controller_lost). `native_gate_pilot_death_suit_hatch`
(default on; false: the arming's suit value 3) keeps the old start. Counted in the status row's `exit=`
(given/hatches/none), events `hatch:k`, `nohatch:k`.

25 Dec: the suit started beside the slot's own ship, also when its player stood aboard another ship of their company
(by the map's teleport): MD's place, the start's pose and push, the hatch and the ship given back to a highway all asked
for the slot's own ship, which can be a sector away. X4's own player leaves the ship they stand in. Now all of them ask
`pvehk_leaves` (the probe by `gate.pilot_death_leaves`): the first ship up from the walker's place, the own one where
there is none (a station). The way home stays the own ship.

Not yet: a hot join while a slot is out, a suit that can die, oxygen.

## 22 Dec: player killed never ends the session (pre-kill evacuation + non-fatal GameOver guard)

Live two-player session (`v0.28.15`) ran 80,057 ticks (~45+ minutes) with 0 desyncs, then both
clients stopped on tick 80,057 with `reason=163 (pilot death) why=player_killed`: slot 1 was walking on foot inside a
dynamic Trader's Corner room (`0xc07cd86`) on Argon Prime while its ship flew at 100 % hull, and X4 killed that room
with `killmethod=13` (`removed`). Because the player was not seated in `player.occupiedship`, `U::Destructible::vfunc150`
(`0x518210`) skipped emergency eject, and `U::Component::KillRecursive` (`0x3e5240`) walked down into `U::Player`
(`0x749b6`), marked `+0xd3 = 1`, fired `U::Player::vfunc9` (`0x7046e0`) -> `GameOver` (`0x5c3660` at `0x70498a`), and
our guard stopped the session (`player_killed`).

Disassembly of `U::Player::vfunc9` (`0x7046e0`), `KillRecursive` (`0x3e5240`), `KillEvent` (`0x3e5730`), and
`Player::TeleportTo` (`0x7154b0`) showed that merely skipping `GameOver` at `0x70498a` is not safe: `0x70498f..0x7049ca`
immediately destroys the scene camera (orphaning `camera_anchor_scene`) and clears `[player+0x4e8]`, `KillRecursive`
recursively kills `player.computer` and sets `+0xd3 = 2`, `vtable[+0x1258]` runs `U::Player::Destroy` (`0x702b10`), and
`Player::TeleportTo` refuses any player with `+0xd1 == 0`.

Two layers now recover cleanly without ending the session:
- **Pre-kill evacuation (`pdeath_kill_guard` at `KillRecursive`'s `0x3e525b` `spare_on_kill` hook):** Before
  `KillRecursive` marks a dying component or its children, if `component` is slot 1's live `U::Player` or any ancestor
  of it (dying room, station, ship, or spacesuit), the guard evacuates slot 1 via X4's own emergency eject
  `0x70efd0(player, 1, 1, 1, 1)` (which works on any `U::Container` `0x6f` inside a `U::Zone` `0x6d` and calls
  `Player::TeleportTo` synchronously with `instant=1`). Slot 1's `U::Player` moves out of the dying subtree with
  `+0xd1 == 1`, `+0xd3 == 0`, camera, HUD, and `player.computer` intact; a direct kill on `U::Player` itself is also
  spared (`return 1`). The dying room/ship still finishes dying cleanly, and slot 1 is flagged for deterministic
  `pilot_death` respawn on the next `pdeath_pass` (`die:1 -> create:1 -> live:1`, with `no_stay = 1` when `delay != 0`
  or killed in a suit).
- **Non-fatal `GameOver` fallback (`pdeath_game_over` at `0x70498a`, and `lx_pdeath_game_over` on Linux Native):** Never
  calls `pnat_async_fail("player_killed")` or sets `pdeath_failed`. Instead it records `pdeath_game_overs`, identifies
  any dying slot via `Component+0xd3 != 0` (defaulting to slot 1), and flags `pdeath_player_killed_mask` so the next
  `pdeath_pass` transitions that slot into the normal `pilot_death` respawn flow.

## 23 Dec: `pdeath_release_held` accepts and dispatches all replay handlers

Live two-player session on `v0.28.17.1` ran 81,637 ticks with zero desyncs before
both clients deterministically stopped on tick 81,638 with `reason=163 (pilot death) death_why=respawn_foreign_handler`. Earlier in the session (around tick 75,440), slot 1
walked on foot and moved the mouse, sending `PSTK_RANGE` `id=7` / `id=8` (mouselook yaw/pitch, `PFOOT_SPLIT_ID`, last
values `-6.0f` and `+0.5f`). When `pstk_frame` replayed those events, `pstk_replay_handlers_ok` accepted both
`U::FirstPersonController`'s range handler (`0xd7d5c0`, via `pfoot_handler_ok`) and the camera handler (`0x122d970`,
skipped during replay via `pfoot_replay_skips`), and `pdeath_note` marked `pdeath_held[1][7] = 1` and
`pdeath_held[1][8] = 1` (mouse-delta ranges rarely end on `0.0f`). When slot 1's ship later died on tick 81,633 and
`stay_first` adopted X4's emergency-eject spacesuit five ticks later (`81633 + PDEATH_SUIT_LAG`), `pdeath_seat(1)`
called `pdeath_release_held()`, which still checked only `pstk_handler_ok` (the six flight/UI handlers) and walked
with raw `pstk_walk`. Neither `0xd7d5c0` nor `0x122d970` is in `pstk_handlers`, so `pdeath_release_held` returned 0
(`respawn_foreign_handler`). The same mismatch also affected any held `pilot_foot` walking state (`0x1a..0x24`, `0x57`)
or walking range (`0xd..0x10`), and raw `pstk_walk` would have called the local camera handler on `7`/`8` or run
`0xd7d3b0` without `pfoot_replay_state`'s session clock.

`pdeath_release_held()` (C `c_kept_dying.h` and Rust `respawn.rs`) now checks `pstk_replay_handlers_ok` and dispatches
releases via `pstk_replay_walk`, keeping exact parity with `pstk_frame` and drop releases (`pstk_release_record`) while
remaining fail-closed against genuinely foreign handlers.

## 26 Dec: the next ship is the player's own company's

At the window's start MD notes for each slot what comes back after a death: the ship's macro, its sector and, until today,
its owner. A player whose ship had gone over to another faction while they sat in it, and then a Resync or a Continue: the
note said that faction. The next new ship (a death, /respawn, the minute a Resync gives a player 1 in the spacesuit) was
made for the stranger. A slot 2..N would have been given the stranger's ship (READING), and a suit made by the same note
was the stranger's too. (This section named that owner as the cause of the stop 163 `respawn_not_in_control` in
aw-0294f-seat-p1-b. WRONG, MEASURED: nx-0295a-seat-p1 has this cure, its new ship is the player's, and it stops at the
same step. The cause is the big ship, next section.)

The probe hands the slot's company to the note now (the identity plan's faction; in one company the player faction), and the
note keeps that. PILOT_RESPAWN_NOTE says both: `owner=` whose the next ship will be, `ship_owner=` whose the noted one is.
Without a plan (a test without identities) the ship's owner stands, as before. A note kept from a saved session, whose player
sits in the suit, has its owner put right too.

## 26 Dec: player 1's new ship is a big one (stop 163)

MEASURED (nx-0294g-seat-p1, rm-0294g-suit-pic, nx-0295a-seat-p1): player 1 out in the spacesuit, /respawn, the ship that
comes back is a battleship: 14 steps after it was made `respawn_not_in_control` ended the session for everybody. An L
destroyer the same, and without /respawn too: who dies in the suit gets the ship 300 steps later. With an M
freighter (nx-0294g-park-p1) the same script went on. The teleport's own event tells them apart in the step it is posted:
PILOT_TELEPORT flags=1/1/0 (its first byte: take the helm) for the freighter, 0/1/0 for the battleship, at the same spot of
the bridge each time.

READING (`0x7143c0`, `0x7154b0`): asked for control, X4 looks for a player's seat only where the ship's control room is a
cockpit (class 0x10) and the pilot post is free; without one the place is the room's transporter and the byte is 0. So a
teleport with control="true" to a big ship ends on foot on its bridge, as every teleport there does. More steps change
nothing.

Now (`respawn.rs` arrive_first): at the seat tick player 1 has arrived when the controller holds the new ship, or when
there is no controller and the player stands inside it (first ancestor of the ship class, as `aboard1` asks). On foot:
the slot lives with that ship, no controller, walking from this tick; the walk to the helm is the player's. What the dead
slot missed is done there: keys held at the death are let go, and the walking context's edge, which X4 raises at the
teleport and whose record a dead slot throws away (MEASURED in the three stopped games: foot edges=3/3/2, foot_on=0), is
recorded once more, as the seat does with the flight control's. The seat asks the same the other way round, a guard: no
road to it was found (a walker's /respawn is refused, and the suit's own teleport comes before the death). Neither: the
slot stays dead and waits up to 1,200 steps (event wait:1, once), and only then the old stop. PILOT_DEATH says `live:1`
alone for a seat, `live:1,foot:1` on foot. All of it is asked of the simulation, the same on every client. Slots 2..N are
put into the seat by our own code and were never hit.

## 27 Dec: a suited player whose left ship is not known could go into no ship

Since 24 Nov X4's entry of a suited player ran for slot k only when the ship it had left was known and alive. The board could
then seat a slot nowhere else: it had to sit in that ship first and stand up from there. Since 20 Dec (d332f890eb) the board
has a way for a slot without a ship: it stands the player in the room X4 names and gives it none. The refusal stayed in front
of it. Behind a load the ship a suit left is known to nobody (the saved player object of slots 2..N names none, and the
session's first numbers fit no later save), so every slot saved out in its suit was refused by every ship, its own
included, while X4 asked again at every step. MEASURED in the Oberth story's last chapter: the suit stood at the pick-up ship,
its docking granted, enter= counted 900 calls and 900 `no_home`; without the load the same hand was aboard 22 steps later.

Now the entry runs for every slot alive and out in its suit, in its own scope as before, never as X4's own player's. What
the refusal kept out is kept out by the questions around it, which stay: a dead slot, or one not (or no longer) in its suit,
returns before it; a suit is never boarded onto itself (the board's note and pass); another slot's ship is no way in.
`no_home` counts, of the entries X4 ran (`x4`), those without a known ship. A slot that boards so has no ship of its own until
it sits down in one; what it owns stays its own.

## A guest whose ship is shot down (27 Dec)

Player 1's half is in `pilot_foot.md` (315e78): X4 throws its own player into a spacesuit where the ship was. Slots 2
to 8 have no player of X4's to throw: the kill guard put the pointer of a slot that stood in the dying room back under
its own ship's cockpit, wherever in the universe that ship was, and a slot at a second seat of the dying ship kept that
ship as the one it sits in. Now the guard notes the ship's ID first (`pvehk_thrown_out`; `out` 1, `ask` 1, the ID in
`home`, no tick due), and the next pass goes the airlock's way with it: the event `thrown:k`, MD's suit in the place
the wreck still has in that step (the probe reads it, row `PILOT_RESPAWN_WRECK`), up as a death's suit and 30 m a slot
to its side (its own pilot's suit goes straight up; two bodies made in one place lie in each other until X4 parts them,
for a late joiner at another step), five steps later the seat in it. There is no ship to start from, so no exit pose,
no push, no hatch. A room that X4 takes away from a ship that lives on throws nobody out: the guard notes the slot when
X4 asks for the SHIP (KillRecursive asks for it before its rooms). The ship's own marks do not say it: a shot ship is
killed with +0xd3 left at 0, and its wreck state (+0x68) comes behind the walk; a first form that read +0xd3 threw
nobody out (aboard-0295gs3-p2). The home stays the slot's own ship. Its own ship destroyed, or lost in the same step,
is the death pass's as before.

## The own ship lost while its player is aboard another one (30 Dec)

A slot 2 to 8 at a post of another ship (gunner, console) is seated and does not walk, so the pass took it for aboard
its own ship: that ship destroyed, the slot was counted dead and woke in a spacesuit (seen in a game with a small ship).
It gets up from the post now (`pfslot_lost_rise`) and is a walker without a ship, as one on foot already was.

The second half is from reading, no game has shown it yet: a large ship leaves a wreck under its own number. `dying` asks
the life byte and the hull; `wreck::is_lost` asks for state 1 (+0x68) too, for a slot on foot or at a post of another sound
ship. A pilot in the own ship is not asked: that is the death pass's as before. `X4MP_LOST_WRECK=0` takes both halves
out; `wreck=` in PILOT_DEATH_STATUS is switch/wrecks taken for a loss/players who got up from a post/players X4 refused it.

X4 may refuse the get-up (no clock, the scope's conditions, no walking controller or not its first update). A cure must not
end the game for that: the slot is counted dead as before it (`refused:k,die:k`; `lost_refused=<count>/<reason>` in the foot
row). These answers come from the world, so every PC takes that road in the same step. Three cases still stop the game,
because one PC may have them alone and the worlds would part: a presentation of its own left open, a fault inside X4's
stand-up, and a scope that did not close as it was. None of these was seen in a game; a C test holds them.

## 31 Dec: a new ship without engines

A game of 0.29.6.2 that began in the Envoy: its player died, and the new Envoy had no engine and no shield. It stood on one
spot for the 43,000 steps until they died again, and so did the next one. X4 wrote `has 4 engine slot(s) but there are no
compatible items available`. MEASURED on 0.29.7 (tbrd1-one-0297e16, player 2, one shared company): engines 4 of 4 before the
death, 0 of 4 behind it, shields 0 of 3, top speed 0; weapons and thruster were there, and player 1's fighter flew.

READING. create_ship without a loadout of its own equips the ship from the wares its owner may use (`0x500a60`, `0x902210`).
The filter (`0x8eea00`) takes a ware when its owner is one of the makers or holds one maker's licence for it; for a ware
tagged onlyownerbuild being a maker is the one way. All that fits the Envoy's engine and shield places is tagged so. The
Xenon's and the Kha'ak's own parts have no such tag, but nobody gives a licence for them.

MEASURED, tbrgen1-0297e16 (three players, a company each, all three logs alike): no company holds the Envoy's licence, and
X4 still gives it engines now and then. It draws by the ship's seed: of four seeds one gave engines and shields, three gave
neither, the same ones for each company. generate_loadout draws anew at every call (1 of 12 had engines). So a player had
luck or not, and 15 kinds of 261 were bare in one drawing, not for ever (tbrships1-0297e16). Equip asks the ship, not the kind.

native_gate_pilot_respawn.xml, Equip: a new ship that has places for engines, shields or a thruster and not one of that kind
gets this kind of part, and nothing else: that of the noted ship (Note keeps `$parts`, X4's own loadout value), else the
simplest X4 makes for the first faction of its list that has it. The same for the ship of a start chosen at a join
(FreshStart). What X4 did equip stays, and nothing is made for a ship that lacks nothing. PILOT_RESPAWN_EQUIP says for each
new ship what came from where (`by=x4`: nothing was lacking) and what it still lacks.

A saved game whose player sits in such a ship: Note equips it at the start of the session (`why=saved`), with the simplest
parts. The sign that our script made it, against one somebody stripped or is building: the save's own note is of a version
before this one (it has no `$parts`; so it is asked once in a game's life), it names this kind of ship and this company, and
there is no engine at all, no wreck of one and none under construction. X4's own menu orders no ship with an empty engine
place (`allowempty` in helper.lua). Shields are not asked: for three big Boron ships one maker has shields and no engine
(tbrships2-0298eq). A first form also asked generate_loadout whether X4 has an engine for this owner: MEASURED on
tbrd2-again2-0298eq, it left player 2's ship bare at the Continue while player 1's flew.

# Pilot present: history

What was found, and why the code is the way it is. The module: `src/native/engine/players/slots/pilot_present.h`
and its parts in `players/slots/pilot_present/`. Newest last.

## 30 Oct: X4's own player takes slot k's identity

Presentation of a stock slot on its own client: client k's camera, HUD and UI present slot k's ship as "the player".
X4's own code runs for presentation and finds slot k's ship when it asks about the player; the simulation never sees
it.

The singleton does not change. A first try ran UI code with the singleton set to slot k's player P_k and faulted at
once (a NULL component into the view-cache transform): P_k was built by the factory and is not in the tree, so it has
no published view cache and no state from a world load. So X4's own player, which has all of that, keeps its object
and takes slot k's identity for the length of a scope (this client's own slot only, frame thread, no slot scope open):
- on the canonical player: parent `+0x70` = slot k's cockpit room, controlled-object vector `+0x308` = P_k's,
  control position `+0x6ab8` = P_k's, the published parent of its view cache for this thread's bank = the room, its
  SIM fields = P_k's;
- on the room: attention 11, live and published. Room slot 703 (`0x76e520`) gives the player's room 11 and another
  ship's cockpit its ship's 9 or less; the simulation's value is back at the exit;
- SIM and DEVICE image regions: a COPY of slot k's store. The store is never touched, so a write refuses itself: it
  is discarded at the exit, and a changed SIM byte is counted with its region (`refused=`). LOCAL stays this
  client's.
At the exit every byte comes back. The camera stays anchored on the canonical player as in stock play; its cockpit
mode then finds slot k's ship through the same walks. The player's own pose in the room is moved from slot 1's seat
to slot k's (another ship model seats its pilot elsewhere in its room, see pilot_eye).

The view cache has two banks. A thread with the MoveWorker's TLS flag reads the bank at index `0x38f4ee0` (`0x3de630`,
`0x3d91e0`: the render walks); every other thread reads the one at `0x38f4eb4` (`0x979f0e`: X4's own readers inside
the scope, the HUD's). When the frame thread's bank is the other one, the scope sets the player's published parent
and the room's published attention in that bank too (pilot_eye's `peye_enter_main`), as in the render bank.

The entry points that open the scope (nothing else runs in it):
- VBI slot 6, UI::CUIController::Move (vtable entry `0x2bc07d8`): the UI and its FFI queries, except the probe's own
  frame (gate.pilot_present_pause / resume: gate modules read the canonical state). A fault inside skips X4's
  LeaveCriticalSection at the bottom of the entry (its lock at `+0x70`), so the fault path leaves it when it is ours;
- VBI slot 10, GameRender::Move (through the render split's wrapper): HUD draw, animation, every camera;
- VBI slot 4: the dispatch of presentation IDs (camera, menus, map, targets);
- the camera's view-bank refill in UniverseFrameUpdate (`0x9fe573`, re-pointed through the near page);
- the camera pick `0x717ed0` at `0x9fe5d0` (crosshair, what is under the cursor): it writes the player's DEVICE
  block from the camera and must not hit ship k itself.

A self-test at the start, in the scope, before any UI runs in it: X4's own GetPlayerOccupiedShipID and the view-cache
ancestor lookup `0x3d91e0` must answer slot k's ship and room (identity_occupied, identity_view_parent: stop 162);
GetPlayerControlledShipID and GetPlayerZoneID are logged (`asks=`). The real engine confirms the overlay and the cache
layout that offline tests cannot.

The HUD's place (mode 'hud', the default; 'camera' leaves it out): the UI anchor (Universe `+0x470/+0x478`,
ui_screen_positions) in a save hangs under the player's own camera_anchor_scene (Universe `+0x428`), so it follows the
player in the scope with no connection at all. Only when it hangs elsewhere (a room) X4's own `0x8e8450` connects it
to the player's cockpit room, in the scope: then a real connection, local to this client. A difference between the PCs
that a 'camera' session does not show comes from this connection. An early version reissued it every tick (571
moves); `hud=mode/moves` should now say 0.

26 Dec: it did not say 0 in players' games (6,301 moves in 6,920 steps, 14,119 in another), one a step for as long as
player 2 looked at the ship from outside (F2; a cutscene does the same). X4 hangs the anchor in the camera's scene
before any room, and that scene hangs on the camera's anchor: the player in the cockpit, the ship from outside. The
check knew only the player and the room, so X4's `0x8e8450` ran again every step and connected the anchor to the place
it already had, with all of the HUD's parts behind it, on that client alone. The camera's scene now counts as the right
place wherever it hangs. Any count above 5 is a fault.

PILOT_PRESENT_DIFF (once at the start, gate.pilot_present_diff): the words where slot 1's ship and room differ from
slot k's in a way that matters (one zero, or small numbers): what a player's presence set on them.

The start, the anchor reissue and the stop run on this client only, inside the frame: the thread's simulation RNG word
is put back around them (`rng_moved=` counts a draw).

Faults: an access violation inside a presentation entry point closes the scope and takes everything down at once, on
the frame thread (UI entry, refill call, the HUD's place: `present_restored=1`), and the session stops (162,
`why=<entry>_fault:<rva>`). `present_fault=` has the address, access, registers and the unwound call chain.

A restore off the frame thread (a stop at the session's end): nothing presents from then on, and the entry and the
calls go back once the frame thread is out of its scope (it waits up to 200 ms). The anchor stays where it is: only
the frame thread may connect it, and the session is over.

The soft target (`+0x6dd0`): what client k selects stays in the scope from then on (its HUD shows it) and rides the
record. Without the UI replay's target family it reaches neither P_k nor another client's simulation, as slot 1's
target stays local on client 1 (`targets=`). With that family it is P_k's own, replayed on every client, and nothing
here keeps it.

Open: other world-changing UI actions as recorded events (they are refused and counted); Player::Move's camera rule
for external views outside slot 1's sector.

## 1 Nov - 9 Nov

- Slot k's eye at its own pilot seat, not slot 1's (pilot_eye).
- Player settings per slot: while armed, the scope also holds slot k's settings in X4's player's fields.
- Hot join: an absent slot presents from its seat's take+3 (seated at H-1, presented from H+3), never before its
  handover; a rejoinable slot presents from the window's start until it is dropped, then from its new H+3.
- Missions per player: the scope holds this client's own active mission; the HUD on the displayed camera.

## 11 Nov: the walking HUD and the game plan

X4 draws the cockpit HUD and the radar while the player controls a ship (`0x9f9250` / `0x55aeb0`: the first entry of
the controlled-object vector `+0x308` is the ship above it). X4's own stand-up empties that; slot k's stand-up keeps
P_k's vector (the seat's checks and the sit-down use it), so client k kept the cockpit HUD and the radar while its
player walked. Inside the scope only, a walking slot's player now shows an empty vector.

The radar, the target monitor, the crosshair and the info bars also follow the UI event "gameplanchange" (cockpit /
firstperson) and Lua's IsFirstPerson(), one byte of the UI manager's presenter (`[[0x6cf18f8]+8]+0x6c`). X4's presenter
sets it and fires the event from two handlers, `0xb3be20` (the player sits: 0) and `0xb3be90` (on foot: 1), reached
from its own player's stand-up and sit-down. A slot's stand-up never runs those on its client, so with the empty
vector alone the speed bar went but the radar and the target monitor stayed, and slot 1's stand-up switched this
client's HUD. Once per tick while presenting the byte is compared with what this client's own slot does, and X4's own
handler for that state runs inside the scope when it differs. The handlers are pinned; without the pins, or after a
fault, the plan is left to X4.

The plan is told again although the byte agrees, twice (at the first presenting pass and 150 ticks later): client k's
slot is seated from the take without any change X4 saw as this client's, and the radar stayed off until the first
stand-up and sit-down. X4's handlers tell the UI only a plan that changed (`0xb3e420`), so the other plan's handler
runs first and then the slot's own.

The click's pick `0x718d50`, which X4 runs right after the frame pick in the frame after a mouse click asked for one
(the flag `0x3d19b08`, cleared at `0x9fe5e3`), fills the records `0x8c2830` uses for a click in the world (`+0x6c40`,
`+0x6cc0`: the seat, a console, a person). Outside the scope it ran as slot 1's player, in another ship: client k's
clicks on foot found nothing (twenty clicks, no pick). Its call site straddles a 16-byte block (no atomic patch), so
the frame pick's wrapper takes it over: flag set, it clears the flag and runs the click's pick in the same scope; X4's
own test then finds the flag clear.

## 12 Nov: on-foot interaction

What a walking player can use is offered through UI messages whose actions test the player themselves.
U::ActivateTransporterRoomAction (vtable `0x2b45a38`, "Use Transporter Room", whose menu holds "Use Spacesuit") is
possible (its vtable `+8`, `0x35d140`) only if the frame pick is on its connection; the player's first-person
controller (`0x9fc670`: the chain at Player `+0x200`) stands in the picked component (its floor words `+0x380`
component, `+0x388` part, `+0x390` the component's id, resolved by `0xcd480`, `+0x398` part); the player's list of
interactables (Player `+0x8a698`: head, count; per ship its connections with a state, `0x73ad30` / `0x73aca0`) has
the connection in state 4; and the player stands close to the part (`0x3db8a0`). The scope kept slot 1's controller
and list on X4's player: on client k the terminal's action was never possible, the target system counted no displayed
action, held the element inactive and never made it the soft target. While this client's slot walks, the scope now
puts P_k's list words on the player and P_k's floor words into the player's controller; slot 1's go back at the exit.
They point into P_k's own state (X4's UI reads it): list words that changed in a scope are counted
(`foot=scopes/moved`) and carried nowhere.

## 14 Nov: client 1's game plan

A slot 2..N's seat and suit changes run X4's sit-down handler too, in that slot's scope and on this process's one UI.
Player 2 took its suit while player 1 walked to its transporter keypad; client 1's byte read cockpit from then on,
with the radar in the walking view and no "Use Transporter Room". Every live pass on client 1 now sets the plan its own
player is in (walks with no control position, or sits), through X4's own handler. In between (the stand-up's
transition, a suit without a control position) the plan is X4's.

## 15-21 Nov

- The HUD's anchor scene without slot 1's head movement (pilot_eye's anchor) so slot k's cockpit HUD no longer slides
  with player 1's steering.
- Station docking and walking into station rooms: the scope's room is the one the slot walked into.
- Factions mode: the slot's own faction in the player faction's place for the scope (faction_present); research per
  faction (research_owner).
- Station control panels (U::HackPanelAction) are possible only while the player holds the panel type's wares, and
  the target monitor lists them against the player's inventory, so the scope also puts P_k's inventory (Player
  `+0x398`) on the player. With slot 1's there, client k's panel was offered by what player 1 carried.

## 24 Nov: player sound

X4 places every sound against a camera (OpenAL's listener stays at the origin, sound init `0x14ed910`). The per-voice
update `0x14f1120 -> 0x14f1740` asks the emitter (a component's `+0x30`, vtable slot 2: `0x3e8470`) for its transform
relative to the listener camera `0x9f9ee0`. In camera mode 0 that answer needs the Cluster (class 0xf, `0x490040 ->
0x3d91e0` over the published view-cache parents) of the camera's bank component (`[camera+0x30+bank*0x2b0]`, X4's
player) to be the emitter's Cluster; otherwise it is 0 and the voice goes to (1e5, 1e5, 1e5) m (`0x14f187c`, constant
`0x2cc2910`), 173 km away: silent. The occlusion (emitter `+0x38`, `0x3e89b0`) takes the listener's room from the
sound manager (`0x6cf15b8`)`+0x88`, which U::Player `0x70bc10` sets from the camera anchor's room in Player::Move
(`0x713094`, the universe update). The sound update is VBI slot 9, XSfx::Base::Move `0x14ea490` (vtable `0x2caf288`,
slot 1 at `0x2caf290`), and it was no presentation entry: on client k it ran with X4's player in slot 1's cockpit and
Cluster, so every sound around slot k's ship (its own guns, engines and travel drive, the others') failed that test.
Player 2 in another system than player 1 heard no positional sound although every start ran; with both players in
one cluster some came back.

Which component: the camera refill `0x9799f0` writes the camera's anchor (`[camera+0x770]`) into the bank (block +0,
with its parents' transforms), and the anchor is X4's player on every client (the camera stays on the canonical
player). A ship's sounds have its `+0x30` interface as emitter (`0x7c8bc0`), slot 2 `0x75a190 -> 0x3e8470`. The same
voice update evaluates the emitter's curves (slot 5 at `0x14f1c72`: Engine `0x54ee80`, the cockpit factor for "the
player's ship" through the player's live parents; Ship `0x7dbef0 -> 0x7dd1d0`, the ship controller's values on the
input bank; slot 6 `0x14f9450` and slot 8 `0x14f1219`): outside a scope those answered for slot 1's ship and input,
lower on client 2.

On client k the sound update's vtable entry is ours (a data CAS, as the UI's): the update runs in the scope, after
X4's own `0x70bc10(X4's player, 0)` in the same scope, so the listener's room is slot k's cockpit room; the sound
manager's room is put back after the update (the universe update sets it every frame). A scope that cannot be opened
(slot k not seated, another scope open) runs X4's update as before (`plain=`). Client 1 never installs it. Render-only
frames NULL the table entry (render_frames), not the vtable. The scope's rules hold: a SIM write is discarded and
counted, and the listener call holds the thread's RNG word. A fault in the update ends presentation as one in the UI
does (162, `why=sound_fault:<rva>`). Pinned: the update, the listener routine and the entry's value; the entry is
checked at every gate tick (stop 221 player sound, `why=sound_entry_lost`, pilot_death's `psnd_check`).

### The sound's source

A sound whose emitter is a slot player P_k or something it holds had no place either: X4 gives a sound its emitter
at the start (`0x14e8ec0`, emitter in r9), the universe's player is the emitter of every "player" sound, and inside
slot k's scope that is P_k, with no published view cache: `0x3e8470` answers 0 and the voice is parked 173 km away.
It hit the first line of every call (SpeakNextLine `0x561330` takes the universe's player as a comm line's emitter at
`0x56160d` and hands it to the sound start at `0x561799`; all 37 lines started in scope 2 during a call were silent,
the 45 its queue started later in no scope were heard), slot k's own ship computer lines, and the UI feedback sounds
X4 starts on the player (the autopilot's `0xd9c920` from `0x72bf20`, time warp, quick dock, boost, target cycling).

The sound start's entry now jumps to a stub: its first two instructions (`mov rax,rsp; mov [rax+0x10],rbx`) run
there before X4's code goes on at +7. Nothing else in the function is touched, so the emitter X4 keeps in its home
slot and in rsi is ours from the start. When the emitter's object is this client's own slot player or has it among
its `+0x70` parents, the emitter becomes X4's own player's (`pslot_p1+0x30`), which is where the listener is.
Another slot's player stays as X4 had it (no place: silent there, as before; its lines are muted there anyway).
Slot 1's player as the emitter of a sound started outside every scope is slot 1's, and would be heard on client k as
its own, so while client k presents its seated slot it gets this client's own slot player's emitter (no place)
instead. A voice line is left to the speech module (the return address `0x56179e` decides): the lines of client k's
own calls that its queue starts later, outside every scope, take X4's player as theirs. Pinned: the whole start
routine and SpeakNextLine's call of it; the entry is checked every gate tick (221, `why=source_entry_lost`).

### A sound's first play

X4 decides at once whether a new voice is heard. The sound start makes the voice (`0x14eed60`, state 1..3, play bit
`+0xe8` bit 0) and plays it there (`0x14e94ce`: `0x14efac0`, alSourcePlay at `0x14efe3d`, then the voice's update
`0x14f1500`), which places and measures it (`0x14f0200`: distance against the range `[voice+0xf0]` or `[def+0xdc]`
km x 1000 x 1.5 + 14 m). A playing voice out of range is stopped at `0x14f171e` for good unless its flags (`+0xe8`:
0x20, 2, bit 9, bit 11) make it virtual (a loop: engine, travel drive), which X4's sound update plays again when it
comes into range. A one-shot (a gun's shot: the bullet's launch effect, an EffectObject whose element sound starts at
`0xd7994a`; an impact, an explosion) is not. Most sounds start in the simulation (Weapon::Move's effects, the effect
creators, the ships' sound sets), outside every scope, so on client k the first placement was from slot 1's view and
slot k's own shots were stopped before the sound update in the scope could place them. Player 2 heard no shot of its
own for a whole game, while engines and travel drive came back.

On client k the play at `0x14e94c7` (`je` over the call, `xor edx,edx; mov rcx,r13`: 7 bytes, one 16-byte block) now
jumps to a stub that asks the rule: a voice with an emitter (`+0x80`) and a place (`+0x60`, 3D) that starts outside
the scope (another thread, or the frame thread with no scope open) is not played there. Its play bit stays, and X4's
sound update, in the scope of the same or the next frame, finds it in state 1..3 with the bit and plays it
(`0x14f1500 -> 0x14efac0`), placed and measured from slot k's view, at the start of its sample. Every other voice plays
at once. The voice, its handle (the start's answer, `[voice+8]`) and every simulation byte stay as they were; the
play draws nothing (the start's two draws, in `0x14eed60`, are before the site and on the sound words). Pinned: the
start, the play `0x14efac0`, the voice update `0x14f1500` and the update loop `0x14f6700`; the site's bytes are checked
every gate tick (stop 223, `why=play_site_lost`).

### The own ship's sound set

X4 starts a ship's own sounds (cockpit ambience, the ship detail group: ship `+0xb68`) when the player's camera
enters it: U::Object::SetParent's anchor test (`0x6ce5cc`) calls `0x97dff0` for the camera's anchor and its
ancestors, which posts CameraEnteredEvent / CameraLeftEvent; Ship slots 366 `0x7cddc0` / 367 `0x7cde70` (every ship
class, the space suit too) recompute attention and call slot 1143 `0x7c8bc0` (start: the list `{[0x395d024]}`, the
name at `0x2f61360`, then 1) / slot 1144 `0x7c8c60` (stop). The test follows view point 1 on every client
(native_gate_camera_context = 'view'), so slot k's ship never had its own sounds on client k: not after boarding,
sitting down, getting up, transport, a suit or a ship change. A sector, zone, gate, highway, dock or undock change
re-parents the ship, not into or out of it, and keeps them, as in stock.

Each presenting pass now finds the ship slot k's player is in (none while it is not seated: dead, in transit, or on
foot in a station) and calls slot 1144 on the one it left (found again by its ID: a destroyed ship stopped its own)
and slot 1143 on the new one, with X4's own arguments; the end of presenting stops the last one. Only the two sound
slots run, never 366/367 (their attention part is simulation). The starts go through the sound start with the ship as
emitter, their draws on the sound words (slot 1143's on the ship sound words when armed), and the first play above
plays them in the scope. Slot 1's ship keeps the sounds the simulation's camera events give it on every client (a 0.05
volume loop with a 10 m range at slot 1's cockpit). Pinned: both handlers and both slots in each of the seven ship
vtables. A fault counts and ends the part (stop 223, `why=context_fault`).

## 25 Nov: gates (pilot_transit) and the HUD's zone (pilot_hud_zone) run inside the UI move's scope.

## 26 Nov: a station is no ship

Until then the ship was the class-0x49 ancestor, X4's class 'object', which a station is too: player 2 walked from its
docked ship onto the dock, the start ran what lies 12 slots behind U::Station's vtable (`0x34fe40`, 1131 slots) and
faulted at `0x7ad8b9` (stop 223, context_fault). A ship is now a component whose vtable is one of the seven ship
vtables (ship_sound). A station's slots 366/367 are X4's empty `0x963b0`, and its vtable ends before slot 1143.

## 2 Dec: the voice stop

X4 stops a voice with its emitter: `0x14ef7b0` takes the voice off the emitter's list only when the emitter is the
voice's own (`+0x80`), else it returns and the voice plays on. The callers find the voice by the handle they kept at
its start (U::Entity's eleven foot sounds, slot 951 the walking noise: handle `+0x424`, its stop slot 952 with the
entity's `+0x30`) and hand their own emitter. A voice the source rule moved was never stopped: client 2's walking
noise (repeat -1, 2D at the listener) played on after player 2's walk had ended. The stop's entry now goes through a
trampoline (its first instruction, `mov [rsp+8],rbx`, on this module's own near page): a stop whose emitter is the
one the rule replaced gets the voice's own emitter; every other stop goes on as it came. It is installed and removed
with the sound's source, pinned with it (and the compare at `+0x7d..+0x8e`), and checked every gate tick with it.
The defines are named PRES_END_*: a STOP define with a number reads as a stop reason to the registry check.

## 3 Dec: player 1's enemy warning on clients 2..N

X4 plays its "enemy nearby" alert (enemywarning/nearby, a 2D sound) from the ObjectEnteredPlayerView handler
`0x6d1130` for X4's own player, slot 1 on every client: `0x7075d0` tests the player's cooldown (`+0x69a0`) and the
relation, reads its ship's Gravidar contacts, starts the sound at `0x707b68` when at most one filtered contact is
left, then sets the cooldown. Client k heard player 1's alert for a hostile near player 1, wherever player 2 was (the
alert started on both clients one step apart). On client k that one call now goes to a stub that counts it and
returns: the start's value is not used (`0x707b6d` overwrites rax), everything around it runs as on client 1 (the
cooldown included), and the start's own draws are the sound system's words, never the simulation's. Client k gets no
alert for its own player (X4 makes none). Pinned: the call's opcode and rel32 to the sound start, and the getter call
`0x7076d0` (to `0x707da0`) of the same function; a mismatch leaves the call as X4 has it (`warn=-1`), the rest of the
sound's source unaffected.

## 5-7 Dec

Slot 1 at a secondary control post counts as seated for client 1's plan; each player's long-range scan charge ring is
its own in the scope (scan_long).

## 25 Dec 2026: a stop inside X4's menus

Since the UI move of a client 2..N runs on the helper beside slot 10's picture (`X4MP_PIPE_HUD` 4), the presentation scope is
one for both threads and has a flag per thread (`pres_opens`, `fpres_opens`), but its saved values exist once. The Leave button
stopped the gate in the click itself, so on the helper: `pres_stop` gave everything back and took down the helper's flag, and
the picture's own exit on the frame thread closed the scope a second time. With a company of its own per player that second
exit read an empty cell, the fault's own clean-up read it again, and X4 closed (a player's game, 0.29.3, step 565,281, in the
picture of the stop). Now a click on Leave only asks, and the probe's own step on the frame thread stops the gate, as it does for
every other end; a stop on the helper takes both flags down; and `fpres_leave` with empty cells gives up its flag alone (why
`left_empty`, counted as `broken`).

## 28 Dec 2026: the ship a player had left stood elsewhere on another PC's radar (X4MP_SCOPE_ORDERS)

Seen in every game of one scene that came far enough (eight of eight, the published 0.29.5.6 among them): player 1 leaves
his ship in a suit behind a Resync, the ship flies on by itself, and from step 1,580 on the radar of its own player has it
at two places on two PCs, 342 m to 1.8 km apart. The world stayed alike; the published copies did not.

Rows of both PCs with the ship's orders, both copies and X4's counts (+0x1e8) showed it. The place order of step 1,488 was the
same on both PCs. On client 1 it ran out after two builds, on client 2 it ran for 530 steps and wrote the copies every few
steps. The count at the ship was 10 on client 1 and -1 on client 2 before that order, so 0 while it ran, and `BuildCache`
0x3d4a80 goes into an object only when its count is not 0 or when something above it has an order. The parent writes the
child's copies all the same, so the ship went on, but nobody counted its order down.

Where the count went: client 2 minus client 1 was -1 at player 1's ship and +1 at player 2's from step 60 on, -3 and +3 from
248, -11 and +10 at the end. The scope hangs X4's player (`+0x70`) under slot k's seat. Orders that began on him in there were
counted up along that chain, and down along his own when they ran out outside of it.

The scope's end now moves what the player's own count has grown by from the one chain to the other (`orders_moved.rs`). The
first idea, a second order that keeps a place's order alive (`contrib/ferrite-place-ends`), was wrong: no second order came.
The native Linux gate (linux/gate_pilot_present.h) lends the player the same way and does not have this yet.

## 30 Dec: a click in the open map seated a player who stood behind the chair

A player's report on 0.29.6: put into the pilot's seat while another player sat down in another ship. The other one had
nothing to do with it (13 seconds lay between the two). The player stood behind the chair of the own ship with the map open and gave
orders there; X4 sets the click flag (`0x3d19b08`) for every mouse click, also one in a menu, and the click's pick went
through the map to the chair. X4 itself does nothing with that pick, but the chair help (`uics_seat_pick`, for a click whose
own action did not come) took it for a sit-down. One of 937 clicks of that session did it.

`pres_click_take` now asks how many menus this client has open (`gate.pilot_foot_menus`, which the UI script tells every
frame, the chat box included) and leaves the chair help out while there is one and for two steps after. Counter
`menu_clicks=`, beside `clicks=`: the clicks of a walking player that were held back. The seated player was never at risk: a seat's
click does nothing to a slot that sits.

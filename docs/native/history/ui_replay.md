# UI replay: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/ui/replay/ui_replay.h` and its Lua surface
`presentation/ui/replay/ui_replay/ui_replay_lua.h`; the Lua side is tools/dev/native_gate_ui_replay_core.lua. Design and inventory:
reports/LOCKSTEP-UI-REPLAY-20261030.txt. Newest last.

## The design (30 Oct)

Stock UI actions that change the world become events of this client's slot: captured before they mutate, carried by
the input wire (section 'ui', kind 0x55), applied on every client at the capture tick plus the agreed delay, in the
slot's scope, through X4's own function.

- Capture only in a local phase: slot 6 (UI::CUIController::Move, whose entry is hooked here), slot 10 (the render
  split's flag), the slot 4 dispatch of presentation ids, an open presentation scope. The local client never applies
  early. Simulation code on the same functions passes through.
- Apply: native events in path_release after the stock records of the tick, slot 1 canonical, slot k inside its slot
  scope. Travel in a scope goes through the activity setter 0x710ed0 (md/modes.xml does not listen on slot k's
  player); slot 1 uses 0x9fd120 / 0x9fd330 (MD on every client). The soft target uses 0x3e73f0 / 0x3e7560. Lua-run
  events (op >= 0x40) run in slot 6 of the same tick from the probe's frame, canonical.
- Section: version | capture tick low 16 bits | count | events (op u8, length u8, data). A component is its runtime
  ID u64 and a 32-bit check of its portable ID (little endian). Runtime IDs are the same on every client under
  native_gate_runtime_ids; a check that differs stops the session.
- Receipt: PUIREP_1:tick:events:hash:results|activity/target of every slot's player (with the autopilot, dock and
  weapons families also the autopilot flag and the active weapon groups; with the flight family the assist and the
  drones armed) joins the pilot receipt, so an event that took on one client only shows at once.
- Refused at capture (nothing ran anywhere, nothing diverged): counted and logged (UI_REPLAY_REFUSED). A section or
  reference that fails, a hook lost, a fault in a replayed call: stop reason 164.

## The families

- travel: 0x9fd120 / 0x9fd330, where StartPlayerActivity, StopPlayerActivity and the action handler 0xd86c80 all end:
  they post startactivity / stopactivity on the singleton. The J key rides the stock record (action 0x12f, replayed
  for slots 2+ with this family).
- target: the two simulation blocks inlined in the UI's soft target writer 0xaecb60 (0xaecfdc clear, 0xaed115 set)
  jump to a stub; the UI half keeps running at once. Match speed (state 0x5b) left the refused list: it reads the
  target through 0x9fcd70, per scope. The clear block starts across a 16-byte boundary, so its patch sits on the
  lookup's result in front of it (mov rbx,rax; test rax,rax; jne 0xaecfdc): the stride repeats those and goes on to the
  stock error path 0xaecfcb without a component.
- orders: RemoveAllOrders and RemoveAllOrders2 captured natively, Lua CreateOrder wrapped in Lua, the queue editor's
  FFI mutators refused with their failure value (counted) unless the queue family captures them.
- autopilot: 0x72bf20 (start: player, target, offset, flags) and 0x72bb10 (stop), where ToggleAutoPilot, the key
  (TOGGLE_AUTOPILOT 0xb3, now run on the client's own dispatch so it reaches them) and Lua StartAutoPilot /
  StopAutoPilot end. The target is resolved on the capturing client from its own guidance (the mission manager, which
  stays local) and travels with the event.
- dock: 0x730ff0 (QuickDock's core), RequestDockAt, RequestDockAtReason, 0x72fe40 (UndockPlayerShip's core); the keys
  DOCK_ACTION 0xaf and UNDOCK 0xd3 ride the stock record into 0x71bac0 in the slot's scope.
- weapons: SetDefensibleActiveWeaponGroup, SetWeaponGroup, SetWeaponMode; the group keys (0x8..0xb, 0x8b..0x9e, ammo
  0x141) ride the stock record into 0xaf1db0 in the slot's scope.
- flight: 0x710d50, the player's flight assist toggle, where ToggleFlightAssist (a tail jump on the singleton) and the
  key's handler 0x71bac0 (TOGGLE_FLIGHT_ASSIST 0xdd, already on the stock record) end. It flips the player's
  +0x6aac/+0x6aad and sets the controller 0x9fc550 gives (0x710ad0 / 0x710cb0); in slot k's scope those are slot k's
  player and controller. The HUD's own-ship buttons (crosshair handling.lua) CycleTurretMode, CycleTurretMissile,
  ToggleDrones and CycleNextDroneMode find the ship through the singleton (+0x70 walk, +0x308 vector: slot k's ship in
  its scope).
  Deployables: LaunchSatellite, LaunchNavBeacon, LaunchResourceProbe, LaunchMine, LaunchLaserTower (ship, macro name;
  the ship interact menu and the map's deploy tables). Each looks the ship and the macro up and calls its core
  (0x4e94f0, 0x4ea370, 0x4eaa30, 0x4e9ba0, 0x4eb0f0): one unit off the ship's stock (+0x510), the launch pose from the
  ship, the object through ComponentFactory::Create 0x8e0250, the launch events at the thread's game time. The create
  draws from the thread's RNG word (the constructor's seed 0x6bb620, the loop at 0x3cf286): at the apply that is the
  simulation's word at the same point of the tick on every client, and the new object takes a shared runtime ID. The
  deploy keys (DEPLOY_* 0x159..0x160 -> 0x71bac0 -> 0x73ff50 and its siblings) stayed refused until 24 Dec: another path
  with its own draw (docs/native/history/pilot_stock.md, the item keys).
  A named ship's settings from the docked menu, the map and the interact menu (SetWeaponArmed, SetAmmoOfWeapon,
  SetTurretGroupMode2 / SetTurretGroupArmed, SetAll[Missile|NonMissile]TurretModes / ...TurretsArmed, SetDroneMode,
  SetDroneTypeArmed, SetAllDronesArmed), a deployable's ActivateObject and SelfDestructComponent, and DropCargo each
  name their object: no singleton, the same call in any scope. None draws from the RNG in its direct calls three deep
  (static reading).
  The docked menu's cover (SetObjectCoverFaction), the player's last chosen cover (SetPlayerLastCoverFaction, the
  singleton's, U::Player +0x8a780) and the stance (SetShipStance): see cover_slots.
  A trader's console on foot (TriggerCompSlotAnimation, 30 Dec): opening the trader's page lights the console up, closing
  it puts it out. Refused until then, with a line on the screen each time. By reading it is not a picture of one PC: the
  export posts a U::TriggerAnimationEvent to the room, its handler the next event of the animation, both in the world's
  event queue. So every client posts it at the same tick; two players at one console switch the same light.
- generic calls (op 5): a hook's arguments by a spec (the player, components as references, bytes, words, 16-byte
  vectors, strings). A check-only argument passes through and predicts the return value. The apply calls the same
  function through its trampoline with the slot's player.
- events (P3): AddUITriggeredEvent and SignalObject from slot 1's menus as Lua-run events (op 0x47): MD's
  player.entity is slot 1's player, so the event means the same on every client. With missions per player, slots 2+
  run them in their own scope.

## The soft target outside the local phases (1 Nov)

In a live census, slot 2's ship died while it was slot 1's soft target. On client 1 the UI's target element of that
ship went with it (its destructor 0xaeb4e0 -> 0xaeb970 -> 0xaecb60, from the simulation's kill, in no local phase):
the target manager cleared it and chose the next one, both blocks ran stock at once, and slot 1's +0x6dd0 changed on
client 1 alone. Client 2's UI targets for slot 2; its element of that ship was nobody's target, so nothing ran. MD's
Player_Changed_Target then took one more shared runtime ID on client 1 and the world parted
(reports/LOCKSTEP-SUIT-VIEW-20261101.txt). The target manager is presentation: what it writes follows this client's
view. The simulation's own writes are MD's set_player_target and clear_player_target (every client, the same tick),
named by their call's return address among the image return addresses above 0xaecb60 (0x1135ea6 behind
call [rax+0x240] at 0x1135ea0; 0x1135f3b behind call 0xae8080 at 0x1135f36). So, outside a local phase:
- MD on the stack: stock at once (target_md=);
- the replay applying, or past the window: stock at once;
- anything else on the frame thread: the UI's own, captured as this client's slot event like a click (target_ui=);
- anything else elsewhere: refused, nothing runs anywhere.
A route the walk cannot unwind is "not MD": captured or refused, never applied on one client. The walk unwinds our
frames by their tables up to the stride, which runs in 0xaecb60's frame, then goes on from the block's resume.

## Events that never fit a tick (17 Nov)

Every tick a playing client's blob (240 bytes) first holds its stock record: 43 bytes and 6 for every key or button
that changed in the tick. The room left for this section is then at most 191 bytes, of which an event can have 185. A
queued event of 186..200 bytes never fitted: it stayed at the queue's head for the rest of the session, and with it
everything that player did afterwards. In a test a person extended a plot and confirmed a station plan whose batch
needed a full part of 200 bytes; from then on the client's 64 queue places filled up and no click of that player
reached the game. The same evening a ship purchase met it (its first part was 200 bytes). The capture now queues
events of at most 160 bytes (room for four changed keys in the same tick; with more the event waits a tick). An event
at the head that no tick has room for is given up with a refusal row (never_fits).

## The queue editor (Nov)

The map's order rows: FFI CreateOrder/CreateOrder2/CreateOrder3 (one function), CreateDeployToStationOrder,
EnableOrder, AdjustOrder, RemoveOrder/RemoveOrder2, ResetOrder, Enable/RemovePlannedDefaultOrder, SetOrderLoop,
SetCurrentLoopOrder (hooked here) and Lua SetOrderParam / RemoveOrderListParam (wrapped by the Lua core): Lua-run
events, applied in call order in the probe's frame on every client, the capturing one included and not earlier.
A create answers at once with what the menu goes on with: the index the order will have, predicted as the queue's
length (GetNumOrders) + 1 + this client's creates on that queue still in flight. Its apply records the index X4 gave
(an alias); the slot's later events that were captured before it applied (their seen count of the slot's applied
creates is lower than its number) take the real index for the predicted one. Every client derives the same aliases
from the same events: a prediction that misses moves where an edit lands, never whether the clients agree. The cost:
the capturing menu sees its own edit after the delay, and a read-back in the same frame (GetNumOrders,
GetPlannedDefaultOrder) still sees the queue before it.

17 Nov: ResetOrderLoop, which the behaviour page's confirm calls before it enables the planned default order
(MapMenu.buttonDefaultOrderConfirm), was uncaptured: the guard refused it and that button stayed blocked, so no player
could change a ship's default behaviour in a session. It is captured now.

## Soft targets that left the world (17 Nov)

X4 keeps a destroyed component as the player's target until the component is deleted; the deletion then tells the
player (the Player Changed Target event, which scripts hear). When a component is deleted is not simulation: a ship
destroyed two ticks after its deep scan finished was deleted a tick later on one client than on the other, and one
client's scripts heard the event. So the target is cleared as soon as the component is out of the world (+0xd1 = 0),
with X4's own clear, at the same tick on every client. The receipt counts an out-of-the-world target as no target, and
a replayed target set or clear on such a component counts as gone.

## Travel for players 2..N: the adapter (Nov)

For slots 2+ the activity start and stop run through an adapter in the slot's scope: travel (X4's own "can travel"
test, then the setter), the long-range scan with scan_long, the scan mode with scan_mode, SETA with seta (every
player asks, the gate sets the one game speed).

The setter tearing a slot's travel down (0x6d9190) posts TravelModeChargeAborted / Stopped on the singleton at once;
U::Player's slots 262 and 264 (0x706000) answer with 0x9fd330 while the activity still reads travel (0x710ed0 writes
it after the teardown). In stock that is an event for MD, harmless by then; here it came back into the adapter and
into the setter (a stack overflow at the stop in live tests). What the setter causes is the setter's: nested starts
and stops are counted and ignored.

The setter's own last step is a ChangedPlayerActivityEvent on the player (0x7113a3, at once: +0x18 the new activity,
+0x1c the old one). On slot k's player that reaches its own listeners only; md/notifications.xml's ModeStarted
("Travel Mode aborted", "disrupted", the scan modes) and every other script nobody owns listen on player 1's object,
so slot k never had those notices. After the setter the same event goes to them as slot k's (pilot_death's
pvehk_forward, in slot k's scope: shown on client k), as X4's post reaches them for its own player.

25 Nov: X4's travel start of slot k's ship running in slot k's scope (pilot_travel) posts TravelModeChargeStarted on
slot k's player, which came back here while the routine had not finished. For X4's own player that start of the
activity is MD's, later (md/modes.xml at the 'startactivity' signal), and the setter then finds the drive charging;
here the setter at once started the drive a second time from inside the first start (four "Travel Mode activated"
for player 2). So the travel start waits for the routine's end, where pilot_travel hands it back.

24 Nov: a travel drive left running by an autopilot that had been stopped. X4's StopPlayerAutoPilot (0x72bb10) leaves
the drive to the autopilot script's own end, which a player 2..N's ship computer may never run. In a two-PC game
player 2 stopped the autopilot while it charged, the drive took the ship to 1420 m/s with no autopilot, and the key
only started the travel the drive already had: the player saw nothing happen. Now the player's travel key, finding a
drive charging or active with no activity and no autopilot, takes the drive over and ends it at once
(travel_left=).

## Diagnostics of activity starts and stops (3 Dec)

One player's travel was stopped by another's hits, and another player's autopilot stopped 61 and 84 ticks after its
starts by a stop of its own client with no log that named the path. The status now carries the last activity starts
and stops this client captured (c) or let X4 run at once (s), and the autopilot's captured starts and stops (a), with
the scope slot and the image return addresses above the hook (act=tick:kind:op*16+activity:scope:frames).

## Another player's ship (0.24.0)

In a manual test another player's ship was offered as the player's own in a menu. The generic calls whose component
arguments are the calling player's own objects (all but a dock request's container: another player's carrier may take
this player's ship) are refused at capture and skipped at the apply when they name another player's ship, the same on
every client; the menus grey it out (native_gate_ui_replay_core.lua K.other_ship_menus).

## A component the other clients cannot name: the autopilot's place (4 Dec)

In a hand test player 1 plotted a course to empty space in the map (the interact menu's "Plot course": GetZoneAt found
a temporary zone already there) and pressed Shift+A 48 times; nothing happened. X4's toggle 0x72bdc0 started the
autopilot on the course each time, AutopilotStart(player, zone, offset in the zone's frame), and each call was refused
at capture as 'unmapped': the zone was the simulation's (made on every client) but had no portable identity (neither
saved nor among the created objects), so the other clients could not be told which component it was.
Now (1) every refusal of a component argument says why (UI_REPLAY_REFUSED_NATIVE tick:what:unmapped:null |
no_runtime_id/... | no_portable/id=.../class=.../macro=...[/sector=...]); (2) AutopilotStart with a target that has a
runtime ID but no portable one, whose sector has one, is sent as that sector and the place in its frame
(GetPositionalOffset of the target in the sector plus the offset). X4's GetObjectPositionInSector answers 0 for a zone
and sent a course 96 km off (one step of the temporary zones' 32 km grid on each axis), so it is not used. This is the
form X4's own course to a place in empty space takes (tempzone_local: GetZoneAt answers the sector; the autopilot's
sector branch, get_safe_pos in the sector), replayed on every client alike. An offset on a rotated target is not
turned: refused, loud (ap_place=placed/rotated/unnamed in the status, the last one with last_ap=).

## The cinematic camera

U::UniverseMapBehavior's five helpers signal the Universe's player (+0x230, slot k's player in its scope) for
md/cinematiccamera.xml, whose cues hold MD state (GalaxyObserver's groups, the manager's reset). They are called from a
client's own key (GameClient: activate), menu (SetPlayerCameraCinematicView: the live stream of a component), cutscene
manager (change target / location: an int) and view switches (deactivate: a byte). Captured in a local phase like a
click, applied on every client at the same tick in the slot's scope. U::Galaxy::vfunc318's deactivate is the
simulation's (no local phase): it passes. Each takes rcx without reading it (passed as 0). The cutscene manager may
set target and location again and again while a camera runs, so only a change is captured.

## Orders of ships a player holds a post on (7 Dec)

In a playtest with player 1 on foot, "Remove all orders and assignments" on its own ship had its queue calls refused
and its assignment removed, and its "Dock at" was refused. A ship whose orders no click of a slot may change is another
player's ship, or any ship a player holds a post on (a PlayerController flies it, or a player sits at one of its
consoles). A player's own ship it holds no post on is the fleet ship X4 has it then: on foot on a station, standing in
it docked, out in its spacesuit.

## Clicks on an object X4 has just ended (25 Dec)

X4's recursive kill sets a component's life byte (+0xd3) to 1, then 2, in the same step on every client. The component
leaves the ID table only when its last handle is given up, and a client's own menus hold handles: for some steps one PC
still finds it and the others do not. An object made in the session loses its identity meanwhile, one of the save keeps
it. A target event asked for the place in the world (+0xd1); calls, queue calls and script events did not: with the
identity lost that PC stopped the session (ui_ref_mismatch), with it kept the call ran on that PC alone.

uirep_resolve now answers "gone" for a component whose life byte is 2, before its identity is asked, for every kind of
event (the world check has read such an object as absent since 14 Nov, world_hash.md); ended= in the status row counts
them on the PC that still had the object, so the PCs' numbers differ. A wreck was not ended: X4 turns
a destroyed ship into one with the kill that leaves the life byte 0, so orders to salvage it run as before. People and
goods, which have no place of their own, are why the calls do not ask +0xd1.

## 25 Dec: an object whose number is another one here

A players' game of 0.29.3, in step for 534,134 steps: one shot of one gun left it at step 534,134 on one PC and at 534,135 on
the other. A shot takes runtime IDs, so for some hundred steps each new object had another ID on the two PCs while every ship
stood alike (both world lists afterwards are equal line for line). In that time player 2 clicked an object made a moment
before: the reference (the sender's ID and the check of its lasting identity) named nothing on the host, was counted stale
there and dropped; player 2's guns followed that target for 19 steps on one PC only. The search by the identity stood there
already, for sector loading and for a journal's replay. Now every reference whose ID does not name its object is searched
by its identity first; only when nobody has it is it gone. In a game in step the ID names it and nothing changes.
`elsewhere=` counts the objects found so. Only an object that lives here
counts for the search: the tables keep the identities of ended objects, and not for the same time on every PC.
Until then an ID that named another object stopped the session (`ui_ref_mismatch`). With parted IDs that is what one PC
sees when the clicked object has ended before the click is carried out, while at the sender nothing has the ID any more: gone
on every PC now, counted in `strangers=`. An object that only one PC has is the step's check to find. A game known out of
sync refuses the whole section as before.

## A mod's calls before the window opens (27 Dec)

MEASURED in md-0296m-gt: a mod refreshes its blacklist in the game's first step and again at step 37, before the players'
window opens (step 40). The three calls were refused (`faction_part:not_live`) on the PC that answers for all, and again
behind the Resync; the mod took them as done and remembered what it had written. Nothing was lost in that game (the list was
the same); with a new sector in it the mod would find it missing later and take it for a sector the player took out
(READING). Its words to the scripts wait for the window since the options of mods, so its calls do too now: while the
answering PC's Lua hears a script's event (`gate.ui_replay_mute(-1)`, native_gate_mod_answers_core.lua) the push queues what
comes before the window, and no section is taken before it opens (`uirep_early`). A player's own call before the window is
refused as before. Order: the calls stand in the queue before the words that wait in the mods' line. Test: test_ui_replay.h.

## A mod's next word waits for its last change (27 Dec)

READING; the game that is to show it red first is md-0296m2-gt-fleet. A mod that keeps a list of X4's (a blacklist) reads it,
adds, writes it back, remembers what it wrote, and takes for "the player took it out" what it does not find at its next word.
On one PC the write is done when the call returns. In a session it runs with this PC's orders some steps later, so of two words in
one moment the second reads the list from before the first and drops what the first put in. Now the push also counts what is
called while a mod's Lua hears a script's event (`gate.ui_replay_mute` gives the count; words to the scripts,
UIREP_OP_LUA_GLOBAL, are not counted). Behind such a change the answering PC sends a mark in the mods' own line (control `w`), and a
word of a name that ever made such a change waits until the mark has run. The PCs that only listen know the change by the calls
taken from them and wait for the same mark: their copy of the mod remembers too, and answers for its own player. Every word that
comes while one waits goes behind it, whatever its name (share-audit): a mod's 'item, item, done' stays in that order. Of nobody's
word the host's PC sends the mark also when its own copy changed nothing (the listener's may have remembered something else and
wait for it). After 120 steps without the mark the wait is given up (MOD_CHANGE_GIVEN_UP), and a listener
waits for that name no more until a mark of that player comes (searches): a change only its own copy makes is never marked. Counters in MOD_ANSWERS_STATE:
`waited=`, `deepest=` (the longest queue), `given_up=`.
Limits: a word that waits reads its notebook later, so a script that writes a newer value there in between is heard with that
one; two players' mods that write one list in the same moment still overwrite each other, as two people would; a mod that
answers from inside another mod's answer ends the outer one's count. Tests: test_native_gate_mod_answers.py, test_ui_replay.h.

## A list one player had made anew (27 Dec)

READING; to be shown by the third sector of md-*-gt-fleet. A mod's word for one player reaches that player's Lua alone, so in one
company the other PCs' copies kept the number of the list that was there before, and the mod's next word, which is nobody's and
which the host's PC answers, was about the old list. Now a word whose answer made a rule is said to the others too, behind that
rule's create (`M.tape`, kind 4 of the long events): the word, its argument, what the answering Lua read in the notebook behind it
and the number of the first rule. Their Lua hears it muted, reads the notebook from what came with it (it is empty by then), and
its creates are told the answerer's numbers (`gate.ui_replay_mute(slot, first)`). A word that made no rule stays its player's; own
companies stay as they are. The first form sent a digest of the word instead: share-audit and searches found that a ship's number
differs from PC to PC, that the notebook was empty by then, and that what the mod said a frame later went out twice.
Counters in MOD_ANSWERS_STATE: `followed=`, `unfollowed=` (the line was full, or the word cannot travel), `loose=`.
Limits: what such a word makes the mod do beside its answer happens on the other PCs too (a menu it opens, a sound, its own
settings file); a change the mod makes by itself a frame later is not muted there: counted for a second and said
(MOD_CHANGE_LOOSE), as the same hole stands open for nobody's words; between the player's click and its mark (some ten steps) a
word that is nobody's is still about the old list; X4 writes its own number into the info it fills, not the stand-in.
Tests: test_native_gate_mod_answers.py, tokens_resolve.rs.

## Whose list a muted create is (27 Dec)

A mod's answer that another PC gives is run here too, its calls taken. A create in it answers the number it has on the
answering PC, so that this PC's copy of the mod goes on with the same list. ui_faction (Rust) asked the Rust half of
this module for the answerer; a kit builds the C half, whose mute never reached it, so every such create got a number of
this PC's own that nothing ever maps. Found by a game: player 2 had a mod's list made anew, player 1's PC then read "no
such list", took the sectors for removed and made a third one. Now asked through C (uirep_answerer, uirep_take_made),
which both halves have. A test of one half alone cannot see this: test_ui_faction.h makes the create under a mute.

## 28 Dec 2026: the timeline's voiced articles

Found by reading: the encyclopedia's timeline page starts an article's film and voice itself (StartCutscene,
StartVoiceSequence2) on the PC where it is open. The film was off already (the previews). The voice is a line of the world's
ship computer, and MD hears its end (event_speak_finished). X4's Envoy story (story_unbihexium, in every ordinary game with
that pack) waits behind the data vault for the film's start or the first line's end, so it went on on the reader's PC alone.

Now the page's start finds no voice (the entry's voice is empty for the length of X4's own update) and the article is a
signal of its reader, `x4lan_article` on the galaxy (K.SLOT_SIGNALS): MD `Article` speaks title and text on every PC at the
same step as the reader's line, so the reader alone hears it; `stop` when the page closes or another article is picked. The
story's own ear is replaced (native_gate_envoy_article.xml): it hears the signal of the player it belongs to (param3).
StopVoiceSequence, which the page and the options menu call on one PC, finds no sequence to stop. Not covered: an article a
mod adds has no voice in a session.

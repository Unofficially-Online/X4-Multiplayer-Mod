# Mission owners: history

What was found, and why the code is the way it is. The module: `players/missions/mission_owners.h` (missions per
player); `mission_waypoint.h` and `offer_discovery.h` are included at its end and have their own notes. Newest last.

## 1 Nov 2026: the model

From the UI missions decision (reports/LOCKSTEP-UI-MISSIONS-20261101.txt, section 4: C1 (i)(ii), C3, C4 and C5), in
its first form for slots 2..N (model (c)): offers stay the session's (the generic missions manager offers around slot
1's player), and whoever accepts one owns it. It needs the pilot slots, the UI replay's missions and events families,
and native_gate_script_rng with its MD bit, whose scopes see every MD frame and its cue.

- Calls (C5): slot k's replayed mission calls (the events family's SignalObject and AddUITriggeredEvent, the missions
  family's briefing, abort and active mission) run on every client inside slot k's scope (`pslot_enter`: the
  universe's player singleton is player k, the canonical player block holds slot k's store). So MD's player.entity,
  player.ship and player.sector are slot k's in every action they reach. A scope that cannot be entered stops the
  replay: the call never runs as slot 1's on some clients.
- Claims (C1 i): an accept by slot k (SignalObject(actor, 'accept', offer), the stock menus' form) claims the offer
  cue (the mission's cue: create_offer cue=, create_mission offercue=) by its runtime ID (cue +8). The ownership table
  is filled by replayed calls only, so it is the same on every client. Not the cue's root instance (+0x170): a library
  mission's root instance can be the manager that made every offer, and a static cue's is its script. An accept of an
  offer another slot owns is refused before its scope and call, on every client (native_gate_ui_replay_core.lua
  `run_one`); each player's menus list only its own and nobody's offers.
- Frames (C1 ii): every MD frame whose cue is an owned cue or one of its descendants (parent chain at cue +0x158,
  nearest owner first; the script RNG's MD scopes: a cue's actions, its timed and waiting checks, its event listeners)
  enters its slot's scope at the frame's start and leaves it at its end, so the mission's objectives, distances,
  inventory and rewards follow player k. A frame already in that slot's scope continues in it (`inside=`); a frame of
  another slot's mission inside a scope is counted (`conflicts=`) and runs in the scope it found.
- Lists: a client's mission menus list its own slot's missions (the probe wraps the Lua list readers by the owner); a
  mission nobody claimed, such as a client's own guidance, stays everybody's. Slot 1's accepts claim too (owner 1: no
  scope, the list rule only).
- Offers (C4): X4's GenericMissions.Manager generates around "the player" (its sector, its relations) at the game's
  start, on its sector change and every ten minutes; that stays slot 1's. For slot k the probe signals our MD cue
  (native_gate_ui_replay.xml SlotOffers) inside slot k's scope at the same tick on every client, and the cue signals
  the manager's EvaluateSectorMissions instantly: the whole selection runs in the scope and reads slot k's sector and
  player. While that call runs, and whenever a frame of a cue slot k owns is on the MD stack, every root instance MD
  makes is claimed for slot k at its construction (the hook on the two calls that construct root instances). The
  selection cue is made in the call; it instantiates the generic mission in a later frame, in slot k's scope because
  the selection is slot k's, so the mission's root is claimed there. The new offer's own cues (distance and sector
  checks, timeout, briefing) then run in slot k's scope, and the offer is not removed because slot 1 is elsewhere.
  The same rule gives an accepted mission's helper cues to its owner. Whoever accepts an offer takes it over. A full
  table drops the claims of cues that are gone.
- Faction (C3): a mission scope of slot k (a frame of an owned cue, a replayed call) runs with g_PlayerFaction = slot
  k's faction (the owner of its ship, `ui_trade`), and puts X4's back when it leaves. In factions mode reward_player,
  player.money and faction.player inside slot k's mission are that player's faction, and a start's story moves its own
  player's relations. Coop: the same faction, nothing changes. Not the piloting scopes.
- Hot join: the table at T rides the package as the probe's 'missions_per_player' state (`mpp_state` on the saver,
  `mpp_restore` on the joiner before its first tick), in table order, so the joiner's frames and hash follow the same
  claims.

Not covered: the join and periodic saves hold the saver's own course, because its Guidance MD state is in that save
too.

## A slot's player not seated yet

A frame of slot k's needs slot k's store to enter. The pilot pass makes the player at take-2 (a late player's at its
enrolment - 2) and seats it one step later; a frame of slot k's between those two passes asked for a scope that could
not open, and the session stopped (stop 161). Now such a frame runs outside every scope, as the AI frames do. Both are
the session's ticks, so every client decides alike; a joiner makes and seats the others in one call.

## The active mission per slot

The mission manager's active mission (+0x78 its ID, +0x80 its index in the missions vector; set by SetActiveMission
0x113b920, which raises cue events 0x63c/0x63d) is per slot. Slot k's simulation scope (`pslot_enter`/`pslot_leave`:
slot k's replayed SetActiveMission, its accept and its missions' frames) runs on slot k's active mission and leaves
the canonical one (slot 1's) as it was, the same on every client. Client k's presentation scope (`pres_enter`/
`pres_leave`) shows slot k's to its own HUD and menus and changes nothing. The index is found again by ID at every
exchange (the vector moves when a mission ends); an ID that is gone is no active mission. The manager's guidance timer
(+0x30 on g_Ticker, flag +0x8c) stays the manager's one: slot k's guidance is refreshed where its scope runs it.

## 19 Nov: a player 2's plotted course

A player 2..N's Plot course made a guidance nobody saw, and Shift+A had no target. The map's Plot course and Remove
course stay local (the Guidance script; script_rng counts its frames). A presentation scope in which X4's Guidance
script ran keeps what it left as slot k's active mission in this client's presentation only (`mpp_course`).

## 1 Dec: the course must not be the simulation's

In a manual game (0.24.0, a split at tick 5891) player 2's course was kept as slot 2's active mission itself on
client 2. The scheduled generic offers of slot 2 at 5890 ran EvaluateSectorMissions in slot 2's scope;
`player.hasactivemission` was true on client 2 and false on client 1, and the clients made a different number of
offers. The course exists on client k alone, so slot k's simulation scopes now run on the simulation's own active
mission of slot k. The course stays shown while the simulation keeps slot k's active mission as it was when the course
was kept (an accept or a mission's end there replaces it).

Player 1 the same way (`mpp_a1_enter`): X4's own manager value is slot 1's, and on client 1 a course of player 1 is
X4's active mission there alone. So every outermost MD and AI frame outside every slot scope runs on the simulation's
slot 1 active mission (`mpp_active[1]`, learnt from the manager at the first frame and moved only by what the
simulation does: a frame's change, a replayed call between frames). X4's own value between frames is client 1's
display: its course while that is valid, else the simulation's. A frame of the Guidance script outside every scope is
this client's own course: it runs on the local player's display value and what it leaves becomes that player's
course (before, client k's EndGuidance moved X4's slot 1 value on client k alone). Readers that saw a course:
GenericMissions (player 1's offers on its sector change and every ten minutes: player.hasactivemission), the Discover
mentor (x4ep1_mentor_subscription), the crisis script, conversations' "Way to".

## 11 Nov: a start's story for its own player

A start's story belongs to the player who took that start (native_gate_story; native_gate_session_start.py
`story_files`). The start script's root cue is a static cue and runs as X4 wrote it; only its condition is the
session's own signal. `gate.mpp_story(k, "<Script>.<Cue>")`, inside slot k's call scope, names it: the next MD frame of
the cue with that path (the script RNG's cue identity, FNV-1a of the static path) claims the cue for slot k, once, and
runs as slot k's with everything below it. Not an instance: in an instance a name that points at a cue of a branch
not started yet is the static cue's, and the signal goes nowhere (X4 logged "Signalled cue ... has no corresponding
listeners").

## 17 Nov and 24 Nov: plots owned by name

A plot that other slots run as copies of their own (tools/dev/native_gate_plot_copies.py) is player 1's own in that
session. `gate.mpp_first("<Script>")` names the stock script before the first tick. The scripts nobody owns hear every
player, and this one would too: player 2's scan, docking or research would advance player 2's copy and player 1's plot.
Its cues are left out there. On 17 Nov the stock plot's mission stood in player 2's mission list too, as every mission
nobody owns does: so the script is player 1's as a claimed cue is. `mpp_slot_of` answers 1 for its cues, so its frames
are slot 1's, its missions are in client 1's lists only and its listeners hear player 1 only. The answer is asked at
every MD frame; a script object found to be named, or not, is remembered by its address (scripts live as long as the
game).

The same by name for another slot (`gate.mpp_first("<Script>", k)`), 24 Nov: a session continued from a save
(src/lockstep/launcher/milestone.py) gives slot k's own plot copies back to slot k before the first tick. Their root
cues were claimed at their begin, by a frame that does not come again, and a load gives every cue a new runtime ID; X4
gives an MD cue value to Lua as nil, so the probe cannot name the cue itself. The script's name is the same in the
save and in the overlay, and every cue of the script is that slot's, as the claim of its root cue made them.

## 21 Nov: a player's own notices (native_gate_notices_per_player)

X4's notices about "the player's ship" (md/notifications.xml: docking granted, queued, too far, aborted, denied, not
possible; docked, with the bridge's "Successfully docked." and the station's welcome; undocked; cover; area damage;
md/npc_usecases.xml Triggers: the bridge's lines when the player's ship is hit) listen on the stock groups that hold
every player's ship and on player 1's object. Their scripts belong to no player, so a frame for player 2's ship ran
outside every scope (the bridge was player 1's: player.room) and the lines followed the same-sector rule of
`speech_local`: player 1's dock was said on both screens, player 2's on none.

The rule: an event frame (SR_CUE: the cue's own record at +0x18 is the event it hears now) of a cue nobody owns in one
of these scripts, whose event.object (+0x20 kind 10 = a component, +0x28 its ID) is a player's ship or that player, is
that player's frame, as a frame of a mission it accepted: slot k's scope and owner for k >= 2, the owner without a
scope for slot 1. Inside the forward of slot k's own event to player 1's listeners (`pilot_death`: the object form
hears it from player 1's object) player 1's object stands for slot k. The root instance the frame makes (an
instantiating notice: OnDocked's instance, whose delayed actions start the bridge's use case, and its DockGreeting) is
claimed for that slot, so its later frames are the slot's too; with the rule on, a frame slot 1 owns claims the root
instances it makes for slot 1. The claims ride the join state with the table.

## 1 Dec: md/modes.xml is player 1's

A playtest found (0.23.0): the host's travel drive, scan mode and long-range scan tinted player 2's cockpit and HUD and
played their mode sounds there, and player 2's own modes showed nothing of the kind. Modes' cues hear
'startactivity', 'stopactivity', 'activitycharged' and the room change on player.entity, which is player 1's object,
and only player 1's modes reach them (slot k's mode keys run X4's StartActivity in slot k's scope, which the UI
replay's adapter answers without MD). So a Modes frame is slot 1's: its set_cockpit_tint, play_sound and the instance's
later frames (Modes.Start's Start_Wait, ModeCharged, Cleanup) show on client 1 only (`md_presentation`);
set_player_activity and every other action run everywhere as before.

## 3 Dec: a scoped event that names nobody

A player 2's shot at a criminal ship (live, 0.25.1: md/notifications.xml PlayerOwnedShipAttacks, the attacked pilot's
line to its attacker) ran in slot 2's scope, named nobody and so was nobody's: the line followed the same-sector rule
and was said on player 1's client, in another sector, and on none of player 2's. Now an event that names no player's
ship or player inside slot k's own scope (k = 2..N) is slot k's; and an event whose object names nobody but whose
parameter (+0x30 kind, +0x38 value) is a player's ship or player is that player's
(event_player_owned_attacked_object: param is the attacker).

## 4 Dec: every other script too (native_gate_shared_groups)

A trigger audit (gap 5): md.Setup's player groups hold every player's ships, so a script nobody owns that listens on
them (event_object_docked, _undocked, _attacked, _killed_object, _incoming_missile ... with
group="global.$PlayerOccupiedShipGroup" and the like) heard player 2's ship, but its frame was player 1's. Now an
event frame of a cue nobody owns, in any script but the forward's denied ones (one player space or per-client state),
whose event.object is the ship, player or ship computer of slot k >= 2, is slot k's frame by the notices' rule, and the
root instances it makes are slot k's. Only the object names the player there (not the parameter, not the open scope);
player 1's ship and every frame of an owned cue are as before.

## A place event's first player

The scripts nobody owns hear slot k's sector, zone and cluster changes inside slot k's scope (`pilot_death`
`pvehk_place`). What such an event starts is slot k's, as player 1's would be in a game of one:

- the cue's own frame for that event is a frame of slot k's (scope and owner, so what it shows and says is client
  k's), and a root instance made in it is slot k's;
- a static cue nobody owned that the event made fire (waiting before the call, active or complete after it; cue state
  at +0x180: 1 waiting, 2 active, 3 complete) is claimed for slot k "once", so its sub-cues follow slot k in their
  later frames: the approach a script checks with its timer, the cutscene and the lines it then starts
  (md/story_terran_prelude.xml: the Teladi scene after a player enters the Asteroid Belt). A one-time scene of the
  world is the first player's. The claim goes when that cue waits again (its script reset it), so a cue the world arms
  again hears every player again.

Scripts that keep one "player space" or per-client state are not handed a place event: the generic missions manager
(an offer's RemoveDueToDistance would drop player 1's offers by player k's position), the client's own guidance
(Guidance), and the two managers of one player space (NPC_Instantiation, Signal_Leaks: player k's sector change would
take player 1's sector's objects away).

## 3 Dec: player 1's own place events (place trees)

Player 1's sector, zone and cluster changes are X4's own posts on player 1's object (`pilot_death` `pvehk_place_post`,
outside every scope). They reached the scripts nobody owns directly, so nothing they started was anybody's: a world
story's scene was shown to every player (0.25.1: md.Story_Hyperion's sighting starts at player 1's sector change,
Hyperion_Sighting_Triggers; its ShowNoise call, the Cryptid Huntress' lines and the full-screen
'OrbitIndefinitelySlower' scene were presented on player 2's client too). Now, as a forwarded place event of slot k
is slot k's:

- a frame of a cue nobody owns that X4's delivery of player 1's place event runs (outside every scope, not a denied
  script) is slot 1's, the root of a place tree of slot 1. The forwarded place frame of slot k is the root of slot k's.
- inside a place tree (its root and every frame it starts on the MD stack), a static cue nobody owns that fires is
  claimed "once" for the tree's slot. The sighting's trigger fires its sibling Hyperion_Sighting_Start with
  signal_cue_instantly; claimed so, the sub-cues that show the call and the scene later are that player's by parent.

Only frames during a place delivery are touched; the same on every client.

## 7 Dec: a shared step's scene (shown scripts)

Player 2's arrival at the Boron prelude's gate (md/lib_generic.xml's patch, md/x4lan_approach_p<k>.xml) fired
Prelude_Boron_DND inside slot 2's approach tree, which claimed it for slot 2. Its check then signalled
Prelude_Boron_Cutscene with signal_cue: a frame of its own after the tree, nobody's, and its full-screen cutscene was
everybody's (player 1, far off, saw player 2's scene for 170 s). Now a claim an approach tree makes (a tree script of a
first player, `gate.mpp_first(name, k, 1)`) marks its script as shown to slot k: a frame of that script nobody owns,
outside every scope, shows and says what slot k's own frames do while that claim stands. The frame runs as it did;
only what it presents is slot k's. A cutscene stays in X4's cutscene list on every client, so every client's save
waits for it as before (X4's reason 9).

## New root instances follow their slot

MD::Cue_CreateInstance 0x1111a40 (this, the static cue, the parent instance) has four callers; two pass no parent and
append the result to the static cue's +0x1a8 list: they make root instances (0x111c472 in Cue_CheckConditions
0x111c290, the instantiating check; 0x111cc68 in Cue_Force). Both calls go through a jump stub on a page of our own
near the image (the shared thunk page was full). A frame's cue is the static cue while its conditions pass and its
actions run, so the frame rule never sees the instance being made: the constructor does. The constructor's head is
pinned (101 bytes; its ID comes from ScriptEventHandler 0xcaab00, called at +0x65), and both calls must be preceded by
`xor r8d,r8d` (no parent). While slot k's own work runs in its scope (its offers' generation, or a frame of a cue it
owns further up the MD stack), the new instance is slot k's: that is how a generation's selection cue, the generic
mission it instantiates in a later frame and an accepted mission's helper cues follow their slot. The hook is
installed on the frame thread at the arming: MD runs on this thread, so no call is inside the two sites then.

## 16 Nov: the MD scheduler's own calls

MDScheduler_Update 0x1121f80 takes its due entries by kind: 1 the timed check of a cue (Cue_CheckConditions, already a
frame of the script RNG and so of an owner's scope), 2 a cue's delayed actions (Cue_RunActions 0x111c5f0, call at
0x112207e), 3 a pending state (Cue_ApplyPendingState 0x111e0a0 at 0x1122071), 4 a forced cue (Cue_Force 0x111cbe0 at
0x1122064), 5 a delayed signal (its listeners' checks are frames again). Kinds 2 to 4 were no frame of anybody: the
actions behind a `<delay>` of slot k's mission ran outside every scope, as player 1. In the mission type tests the step
five seconds after slot 2's accept gave its items to player 1 and measured from player 1's ship, and slot 2 timed out
in every library; a cue that such a call completed registered its children's player listeners on player 1. The three
now go through the frame enter/leave like every other frame of that cue.

How: kinds 3 and 4 by re-pointing their calls. Kind 2's call lies in the 16-byte block that the timed-check module
(`script_rng_md`) exchanges for kind 1's call, so its bytes stay X4's: the branch that leads to it (0x1122037
`je kind 2; sub ecx,1`, five bytes) jumps to a stub on our page that runs the hook for kind 2 and does the same
`sub ecx,1` for the others before going back. Several modules pin the whole scheduler routine before they arm, the
timed-check module among them, so these three go in after them (`gate.mpp_sched()`, once the MD modules are armed).
Kind 2's stub calls in the scheduler's frame, so it has an unwind entry. A build that differs keeps X4's calls.

The bytes: the branch at 0x1122037 is `je 0x112207b; sub ecx,1`. Kind 2's stub (64 bytes on our page, after the
constructor's stub) is `jne +29; mov rcx,rsi; mov rax,<hook>; call rax; jmp [the loop 0x1121fd3]`, then at +31
`sub ecx,1; jmp [0x112203c]`. Kinds 3 and 4 get a 32-byte jump stub each; their calls are checked to be
`mov rcx,rsi; call <routine>`. The writes are plain writes on the frame thread, MD's own, like the constructor's two
calls.

## 11 Nov and 25 Nov: AI frames of a slot's own entities (native_gate_missions_per_player_ai_frames)

X4 runs a few AI scripts on "the player": on the player entity and its children, above all the ship computer, which
runs move.autopilot. Such a script asks for the player by name (player.entity, player.computer, player.age,
player.activemissionwaypoint, stop_player_autopilot). The start of slot k's autopilot is replayed inside slot k's
scope and the script's first slice runs there, but every later frame came from the AI update outside any scope, where
the player is slot 1's. On 11 Nov move.autopilot's own check `$ship.pilot != player.entity` at its label start then
failed with "You are not piloting this ship" for a player who was, and its stop_player_autopilot stopped slot 1's.

The rule: an AI frame whose script context's entity (AIScriptContext +0x120) is slot k's player or a component whose
parent (+0x70) is that player, k >= 2, runs in slot k's scope with slot k's faction. Inside slot k's scope already: as
it is. Inside another slot's scope: as it is, counted. It is not an owned mission frame. A scope that cannot open now
(no store yet, a presentation scope, inside X4's controller update) is not asked for: the frame runs as before.

25 Nov, turrets per player: the entities aboard the ship a player 2..N sits in also count. Its defence computer runs
the turret script (fight.attack.object.medium / capital), its engineer computer the repairs. On player 1's ship that
script reads "the player" as its own (`this.ship.assignedpilot`, `player.target`, `player.occupiedship`,
event_player_changed_target). Outside every scope a player 2..N's ship has no pilot and `player` is player 1: that
ship's turrets never fired in any attack mode. So a frame whose entity is aboard the ship slot k is seated in (an
ancestor within 4 parent steps; seated and not walking) also runs in slot k's scope. The turrets' own pick is X4's
native weapon-mode update, outside every script (`turret_assist`).

## 3 Dec: what a player's own AI scripts show

move.autopilot tells its refusals as notifications ("This ship is docked", "You are not piloting this ship", "Target is
invalid. Deactivating autopilot.", text {10002,923..925}). `md_presentation` kept an action on its owner's client by
`mpp_show_slot`, which named owned MD frames only, so an AI frame's notification showed on every client. In a two-PC
game player 1's autopilot start failed (no gate path to its target) and player 2, under its own autopilot, read player
1's "Target is invalid" on its own screen while its autopilot flew on. Now an AI frame of slot k's own entities counts
for slot k in `mpp_show_slot` while slot k's scope is open, and an AI frame whose entity is X4's own player or its
ship computer counts for slot 1 outside every scope. Presentation only.

## 24 Nov and 7 Dec: another player's mission is never a slot's active one

24 Nov, two-PC game, client 2: player 2's course ended (EndGuidance) and the manager made the only other mission,
player 1's Terran Cadet story, the active one; kept as player 2's course, the next Shift+A flew player 2 to player 1's
story target. So a presentation scope may keep only none, a mission slot k owns, or one of the Guidance script's own
that nobody owns (this client's course).

7 Dec, client 1: player 1's "way to the wharf" guidance ended and X4 made player 2's Terran cadet story the active one;
the save kept it active and after the continue client 1's HUD led player 1 to player 2's satellite. When the active
mission ends, X4's manager makes the next mission of its list the active one, whoever's it is. So a change that names a
mission another slot owns is refused, for slot 1's frames as for slot k's scopes and replayed calls: the slot keeps
what it had while that is still a mission, else none. A mission nobody owns (an upkeep mission, a client's own
guidance) is anybody's. A continued game's repair (`gate.mpp_active_repair`) clears such a slot's active mission once.

## 27 Nov: a continued game's active missions

A save holds the manager's active mission only (slot 1's), and before the first tick, where a joiner's table is
restored, X4's mission list is still empty: in a three-player continue players 2 and 3 had no active mission, no
course on the HUD and no Shift+A target. So the probe sets slot k's saved active mission at one fixed tick on every
client, after the saved claims are back (native_gate_probe.lua `continue_active`).

## 6 Dec: the joiner's table restored at admission

The probe's restore came in the joiner's first frame after T+1 was issued, when step T+1's claims were already
counted; in a headless server proof the second joiner refused its table, with a playing first joiner's claims made at
T+1. The joiner's admission now restores the table natively (`join.h` `join_admit_mpp`), and the probe's restore of
that same text answers 1.

## 7 Dec: an owned frame runs in its owner's scope

Player 2's click, in slot 2's scope, signalled the galaxy, and every Look cue of player 1's own missions heard it
there with player.entity = player 2: player 1's mission then acted on player 2. Now an owned cue's frame inside another
slot's scope leaves that scope (slot 1's: no scope, the canonical player; slot k's: slot k's entered) and the scope it
left is entered again when the frame ends, as `pslot_call_begin` does for a controller call. Owned cues only (claims,
a first player's script); notices, place trees and offers keep their rule. Where a switch is refused (a presentation
scope, off the frame thread, no live player of the owner) the frame runs where it is, counted. `MPP_SWITCH` rows list
each switch and refusal. `mpp_switch_on` is always 1; 0 would be the rule before this change.

## Player 1's offers are player 1's

X4's generic missions manager makes the session's offers around "the player", outside every slot scope: around player
1. A frame of its cues (static path GenericMissions.Manager.*: EvaluateSectorMissions, SelectMission and children)
outside every scope and outside a slot's generation is slot 1's, so the root instances it makes (the offered generic
missions) are claimed for slot 1 at construction, as slot k's are in its own generation. Each client's offer lists then
hold its own player's offers. Inside slot k's scope (SlotOffers, a replayed accept) the manager's frames stay slot k's.

## The live stream belongs to the player who started it (19 Dec)

The owner's report of 0.27.x: player 1's live stream view showed for both players. The script CinematicCamera runs on
every client. Its manager cue starts on a signal on the player's own entity (the map's and the interact menu's live
stream, the camera key) or on a conversation's outcome (a station manager, a faction representative, a diplomat).
Player 2's signal was slot 2's frame by the shared groups' rule; that rule is for slots 2..N only, so player 1's frame
was nobody's: its banner, fades and full-screen shots ran on every client. The stream's later shots were nobody's
frames for either player: X4 makes them from timers, or from events of what the camera watches.

Now CinematicCamera is a notice script (`mpp_notice_names`) with a rule of its own, `mpp_camera_slot`:

- a signal on a player's own entity is that player's frame, slot 1's too (slot k's forwarded signal stays slot k's);
- the manager cue's frame in a conversation's event is the talker's: the open scope's slot, or slot 1 when
  conversation_owner says the event is of slot 1's conversation;
- every other event of the script names what the camera watches, or who attacked it. A player's ship there does not make
  the frame that player's (the groups' rule did so for slots 2..N: a stream of player 1 that watched player 2's ship
  changed hands). Such a frame is nobody's.

The manager cue's frame also notes the streamer (`mpp_camera_by`), and a nobody's frame of the script outside every
scope shows for the streamer, as a shown script's does (`mpp_camera_shown`): no scope, no claim. The rule that opens a
scope never reads the note, because a client that joined during a stream has none; there the rest of that stream shows
as before, for everybody. The other notice scripts keep their rule. Switch: native_gate_notices_per_player (on). Status:
the MPP row's `camera=<streamer>/<frames shown for the streamer>`; each owned frame is an `MPP_NOTICE` row with the cue's
name. Tests: src/native/engine/x4/mission_owners/test_camera.h (synthetic memory, not the game).

## 25 Dec: player 1's stream after another player's

A test game (two players, one after the other three streams each) showed player 2's streams on player 2's screen alone,
but none of player 1's three started afterwards. Player 2's forwarded signal had made the manager cue fire, so the cue
was slot 2's "until it waits again" (`mpp_place_fired`). When a stream ends the script resets the manager, and X4 does
that in one call (Cue_Disable 0x111dd40: state 0, then EnterWaiting): the cue listens again on whoever is the player in
that very frame. The frame was slot 2's, because the claim went only at the next frame of the waiting cue. So the manager
listened on player 2, and player 1's signal was heard by nobody until player 2 streamed once more. The status row showed it:
place= frames/claims/released/denied counted a claim at player 2's first and third stream and none at the second.

Now the claim on the stream's manager goes at the reset itself (`mpp_camera_resets`: the wanted state, +0x184, is 0), so
that frame is nobody's and the manager listens on player 1 as at the game's start; slot k's signal is forwarded there.
Only this script: another shared cue that slot k makes fire and that resets itself has the same gap, but its reset may
also take a mission away, which has to stay in slot k's scope. Test: test_camera.h.

## A course goes on when the mission under it goes (25 Dec)

A course is its player's display over the simulation's active mission. It counted as valid only while that mission stayed
the same, so it went out of view when the mission was completed, failed or aborted, though it was still in the player's
list (seen in a test game with an abort). In X4 alone a course has the active place, so another mission's end does not
touch it. In a session X4 removes the mission that is active in the simulation and takes the mission that was active
before it, or none; both are X4's choice for the simulation, not the player's.

Now the change of a slot's active mission (`mpp_active_move`) keeps the course over what the simulation has, when the
mission before is gone and the new one is none or older than the frame. X4 appends new missions, so one made in the same
frame stands behind the missions of the frame's beginning: it takes the place from the course, as in X4. The HUD heard
X4's change; it looks again when the counter below rose (the probe's `HUD_MISSION why=course`). Not from the native
code: player 2..N's scope is still open there, and the HUD's call refuses inside a scope. Only one client's display
changes; the simulation does not read it.

Status: the third number of the MPP row's `coursemsg=`. Tests: mission_course.h, active_apply.rs (synthetic memory).

## The order in which missions were active (25 Dec)

X4 numbers every change of the active place: the mission's own number (+0x580) comes from a counter in the manager
(+0x88), and when nothing is active every mission's number is 0 again. RemoveMission reads the numbers for a script's
`activate="previous"` alone: it takes the mission with the highest, never one with 0. Two of X4's scripts say that: the
Guidance script when a course ends, and the headquarters story when its first mission ends
(`x4ep1_mentor_subscription`), which also asks whether the player has an active mission.

A course takes the active place on its player's client only, so these numbers were that client's own:

- with a course in the list, the story's 'previous' took the course there and the mission before everywhere else. The
  rule for courses then kept 'none' for the simulation on that one client;
- a course that ended over nothing wiped the numbers of all missions there, the other players' too.

Now a frame of the Guidance script leaves the numbers and the counter as it found them, and a mission made in it, the
course, has 0 (`mpp_order_enter` / `mpp_order_leave`, players/missions/mission_owners/active_order.h; Rust:
order_apply.rs). Every road of a course goes through such a frame: the frame rule's own, a presentation scope's and
the scheduler's delayed actions.

Limit: 'previous' can still name another player's mission, the same on every client; that is refused and the player has
no active mission then. X4 alone would take that player's own older one.

Status: the fourth and fifth number of the MPP row's `coursemsg=`: numbers put back, frames whose missions could not be
read. Tests: mission_course.h, order_apply.rs (synthetic memory).

## 26 Dec: a sold ship is taken apart with a player inside

X4's order for a sold ship (order.build.recycle) flies it to the yard and, before it is taken apart, looks every 10 s
whether 'the player' is aboard; after two minutes it puts them off by a forced teleport. It asks for X4's own player
alone. A slot 2..N on foot in that ship was not seen: the ship was taken apart with them inside (READ, no game yet).

Now that one order runs in the scope of the first slot 2..N on foot in the ship its pilot flies (`mpp_ai_scrap_of`),
whoever sold it. When that one is out, the next; with none left it asks for X4's own player as before. Every other script
of a ship a slot only walks in stays outside the slots' scopes, as it was: the order is known by its name, so no other
script can change.

The forced teleport then goes to the slot's player (TeleportPlayerAction 0xbeb400 takes the universe's player), whose
handler puts a walking slot into the room X4 chose (pilot_teleport.h). A teleport into a seat is held there: the order
then waits on with the player aboard, and no ship is taken apart.

That a slot stands up in the ship it sold is not this part's: X4's owner change does it for its own player alone, and for
slots 2..N the on-foot module has to (pilot_foot_slots). One who stays at the helm is not on foot: the order asks nothing
for them, as before.

Status: ` ai_scrap=` behind ai=: frames of that order given to a slot.

## 26 Dec: a story nobody accepts belongs to who brings it on

A report on 0.29.4: player 2 played the Terran cadet's story to its end (its own copy), was sent to a research ship, flew
there twice, and nothing happened. The mission is the headquarters story of the Terran extension: one script per game,
handed over by every player's copy of the story before it. No offer is accepted in it, so nothing claimed it, and its
steps ask once a second whether THE PLAYER is there: player 1. Its later chapters are brothers of the first one, begun by
plain signals: a claim of one step ("once", as a place tree makes it) would have ended at the next chapter.

So a story can be one player's as a whole: a patch of ours adds a step X4LAN_StoryTake to the story's first cue
(tools/dev/native_gate_hq_story_players.xml) and signals it through player k's approach relay. When that step fires in
slot k's tree, the script's first cue above it is claimed for slot k for good, the way an accepted offer claims its cue,
and claims "once" of single steps below it go: the nearest owner would win over the story's. Everything after that is
the known path (frames, lists, company, saves, a continue, a late guest). The claim is made by a cue's frame, so at the
same step on every client. Counted in story=<asked>/<claimed>: a story taken so is claimed without an ask.

Who gets it: a player whose own copy of the story before it has handed over. When player 1 was not given it, that player
has it at once, else player 1 passing within 3 km of the ship would still take it (the stock step asks player 1, given or
not). When player 1 was given it too, who comes to the ship first. The check asks as `player`: in a story that is slot k's
it runs as slot k and so asks no more, without a mark of its own in the save.

The other stories nobody accepts (the Paranid, Split, covert operations, Timelines and welfare ones) can take the same step,
each with its own rule for when.

## 26 Dec: 'the player's company' in a payment

Inside a slot's frames the constant company of X4's own player is the slot's, at the two places that copy a constant
(`mpp_faction_literal`). X4's pay action copies its payer and receiver itself, so there the word stayed player 1's: with a
company each, player 2 shot a criminal's ship, the thanks ran in their name and moved their company's standing, and the
credits went to player 1's company (MEASURED on 0.29.4 in two games, both PCs alike). A mod's file that pays 'the player'
meets the same.

The cure stands at the action, not at a script: its Execute (one entry of one table) is ours. Inside a slot 2..N faction
scope X4's own runs on a copy of the action whose constant payer or receiver is the slot's company; X4's action is never
written. A company a script reads from anywhere else (a variable, an object's owner, an expression) is no constant and
stays. Outside a slot's scope, in player 1's own and in one shared company nothing opens, so X4's own action runs.

No new pin: the entry must hold X4's Execute and three pieces of its code must say where payer and receiver lie, else the
entry stays X4's.

Not for a session whose sectors are shared between the PCs before far payments go through that part's code.

Of the stock scripts' lines that pay with this word one hands its goods over in another step, begun by a plain signal and
so in nobody's name: the ship the Timelines epilogue sells. native_gate_raceship_payer.xml lets that step run in the
payer's frame, else player 2 would pay and player 1 get the ship.

Status: ` pay_word=` at the row's end: the entry is ours, payments in a slot's name, the cents its company got and gave.
Tests: pay_apply.rs, test_mission_owners.h (constants, a variable, another company, no scope).

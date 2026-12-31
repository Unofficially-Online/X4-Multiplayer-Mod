# Anim clock: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/render/anim_clock.h`. The playtest notes:
docs/PLAYTEST.md "Big battles: animated parts on one clock". Newest last.

## 26 Nov 2026: a turret shot on one client alone

In the showcase's observe battle (two clients on one PC, player 2 on a Terran destroyer's bridge, player 1's fighter
beside it, each player in X4's target view of another ship) the destroyer's turret shot at tick 2,264 on client 1
alone: the first difference of the run (one weapon key). At 2,256 X4's weapon-mode update picked a target for it on
client 1 and none on client 2. The pick's arc check reads the turret's launch frame through its skeleton (slot
0x1ec8 = 0x81c960 -> 0xe22b70), and that frame was not the same on the two clients with every joint at rest:
(-2.28, 5.34, 7.27) on client 1, (-2.28, 2.37, 3.75) on client 2 at 2,200, client 2's moving to client 1's over the
next fifty ticks. The turret's part animation ran on two timelines. The set-state watch (anim_listeners) showed it:
client 1 drew the destroyer from the start (its exterior, 250 m away) and its render pass had moved the turret's
sequence on long before; client 2 (on the bridge) never drew it, and the simulation moved it on at 2,256, inside the
arc check itself (0x80bfdd -> 0x81ca57 -> 0xe22f12 -> 0x74c37a -> 0x1165440 -> 0x1165ee0).

## What X4 does (static reading, 9.00)

A sequence (0x90 bytes) holds its queued stages from a start +0x08. Its stage at time t (0x1165ee0, the cached
sample every reader of an animated part goes through: aim and arc frames, the nav mesh's gather of fences and doors,
the render pass) walks the stages, each its length (+0xa0, a float) after the one before. When t is past all of
them it asks the sequence's control unit for the next state (vtable slot 6, the call at 0x1165f96; the
SequenceControlUnit's is 0x1169f40), and that sets the state (0x116a1f0 -> 0x1165930) starting at the thread's game
time TLS+0x300. So when the last stage is over, the next one starts when somebody first looks, not when the last one
ended. A client that draws the object samples it every frame and goes on at once; one that does not goes on when the
simulation first reads it, so from there on the part's pose (a turret's deploy, a bay door, a fence) runs later there.

## The clock

The five bytes at 0x1165f91 (xor r8d,r8d; mov dl,1: the call's arguments, inside one 16-byte block) become a jump to
a stub on a page near the image. The stub hands the unit, its slot 6 and the end of the finished stages (xmm1 there:
the start plus every stage's length, as the walk summed them) to `animc_advance`, entered as X4's call would be.
That sets the thread's game time to that end for the call and puts it back. So every client, and every sampler on
it, goes on at the time the last stage ended: the time a sampler that looked at every instant would have taken,
within a frame.

A sampler ahead of the simulation (the render samples at its display time, a step ahead in a predicted frame) does
not move a sequence on before the game time (the timer's, the same on every client) has reached its end: the sample
keeps the last stage. The part's pose becomes a function of the simulation's time alone. Every control unit goes
through the same call (sequences, engine jets, cargo fill, fog, highway, look-at).

The stub leaves no frame of its own: it pushes the return address X4's own call pushes (0x1165f99) and jumps to the
handler, which returns there. A stack walk from inside the advance (the listeners' serving asks for the scope and the
cache build up the stack; view_points' triggers) then sees exactly X4's frames. A first version called the handler
from the page, and every set-state row of an advance ended at 0x116a03b; an unwind entry for the page
(RtlAddFunctionTable) did not help RtlCaptureStackBackTrace, which still stopped there (27 Nov).

## 27 Nov 2026: who moves it on (rule 'any')

The regenerate of player 2's frigate ran on client 1 alone at tick 8,631, the nav mesh part of the digest apart from
8,641. The clock makes when a sequence goes on the same everywhere, but not who moves it on: the first sampler does,
and with it everything the step does on the spot. The set-state serves the listeners waiting for the new state
(0x116a1f0 -> 0x1169a90: an AnimationTickedEvent per listener, posted at once). At 8,617 client 2's cache build
(U::Component::BuildCache, the publication its cameras ask for) sampled the frigate's docking-bay fence: the sequence
went on there, and the listener rule (anim_listeners) held the post, so the fence's DockingBayFenceStateListener kept
waiting for a state client 2 had already reached. At 8,629 the simulation's sample (the fence's physics shape,
XPhys::Body_UpdateShape 0xbff80 -> 0xc6580 -> GetNodeTransform 0x74c2d0 -> 0x1165440 -> 0x1165ee0) moved it on on
client 1 only, which served the listener; its handler 0x116e660 asked for the frigate's rebuild (0x75b440, call
0x116e7e1). Client 2 had nothing left to move on.

So a SequenceControlUnit with a listener waiting does not go on in what a client draws (the render pass, a camera
event, a cache build on the stack; a player's own presentation scope, UI Move, view calls and dispatch are that
player's code, as player 1's runs unscoped: player 2's transporter menu did not open while the presentation scope was
held too). The sample keeps the last stage and the simulation's next sample moves it on, at the stages' end, on every
client in the same tick, and serves its listeners there. A unit without waiting listeners goes on as before.

Rule 'next' (a comparison) holds only when a listener waits for the unit's next state ([unit+0x30] against each
waiting listener's slot 0x11b0, the first words as 0x1169a90 compares them). Not enough: a state with an
unconditional transition goes on at once in the same set-state (0x116a060 -> 0x1169dd0 -> slot 6), so the listener of
the state after it is served in what the client draws (28 Nov); a transition also posts the state's events and may
draw a weighted target (0x4759e0 -> 0x14ddf70).

A held sample must not leave its answer in the sequence's cache (+0x60 the stage, +0x68 its time; the sample returns
the cached stage for a time within 1e-7 of +0x68 without walking). A simulation sample at the same game time later in
the tick would get the held answer and not go on there while a peer that sampled nothing goes on. Both holds set +0x68
to +infinity: no hit and no store until the next set-state, whose stage queue 0x1165930 puts -1 there. 0x1165ee0 is
the only reader of +0x68 (the queue the only other writer).

## 30 Nov 2026: units that hear events (rule 'events')

A capital ship's guns fired at 3,415 on client 1 and 3,522 on client 2 (the split at 3,416). Their units (vtable
0x2c80090, made on both clients in the simulation at 1,905) took the stance events alike at 1,937 and 1,945 and stood
in a timed state with no transition an event takes. When its stage ended, client 2, which watched the capital, moved
them on in what it drew (its cache build at 2,029, the render pass inside its presentation scope at 2,030), while
nobody waited on them, so 'any' let it through. The step reached a state through a transition without conditions,
and the set-state's Attach (0x116a060) registered the unit's listener face (+0x10) on the owner for that state's
trigger types: 0x86, the stance event 0x80ca10 posts, and 0x1fc. Client 1 drew six of the eight guns not at all:
their units stayed and registered nothing. At 3,385 the next stance event reached every gun on client 2 and one on
client 1. So a step that nobody waits on still changes what the simulation hears: the state a unit is in decides
which events it takes.

Rule 'events' also holds, in what a client draws, the step of a unit whose state machine takes events: a state of its
definition ([unit+0x38], {begin, end} of state pointers) has a transition (state +0x30 {begin, end}, 0x90 bytes each)
with triggers (+0x58 {begin, end}; none: taken at once) and event types (+0x70 {begin, end}, four bytes each), as
Attach registers them (0x116a0b6..0x116a132). The verdict is the definition's and kept per definition (a hash of
4,096 by address; a hit is checked against {begin, end}, as a freed definition's memory may be taken by another).

Narrowed to weapons (30 Nov): held that way, every event-driven part a client draws waited (about 120 holds a tick a
client): a build module's room, builder ships and production modules near the docked players, which both clients
drew alike. The holds fixed nothing there but moved those parts' steps to the simulation's next sample: the nav mesh
gathered other poses from tick 14 and player 2's walk took 64 turns instead of 39. The event types do not tell a gun
from a door: every event-driven definition of one test (271) lists the same two, 2 and the stance event 0x86. The
owner does: the guns were turrets. So 'events' holds a unit nobody waits on only when its definition takes events and
its owner ([[unit+8]+0x58], the registry's object of that ID, as Find 0xced70 reads it) is a weapon: U::Weapon,
U::Turret, U::MissileTurret, U::MissileLauncher or U::BombLauncher by its primary vtable (RTTI-checked in the native
test). Both halves are the same on every client: the definition is asset data, the owner is the same component
everywhere. ANIM_CLOCK_DEF_ROW shows each kept definition.

## 5-6 Dec 2026: docking bays and production modules

With three clients and player 1 standing on foot on a station's dock: a docking bay's own parts are U::DockingBay
units of event-driven definitions too, and the client whose player stands among them draws them close up. Client 1's
render and cache build stepped sixteen part units of a bay into their loop state where clients 2 and 3 never sampled
them; at 10,340 a docking ship's event reached the bay: the fence closed on every client, and on client 1 alone the
sixteen units took the event too, in the simulation (through the event dispatch 0x9a1ae4). A split of that kind: client
1 alone ran a docking ship's dock range test otherwise at that station (14,901..14,960), its motion apart at the next
census.

A DockingBay hold removed the difference, but the bay's pulsing pad and rail lights then stood still for the player on
the pad (pictures synced to ticks: moving pixels 83/220/172 -> 3/2/30). So bays (and production modules, whose units
client 1 had also stepped alone) were not held at first: their units were caught up before each due event their owner
got, and the steps' next-state picks are keyed, so whoever stepped a unit before, every client has it in the same
state with the same registrations when the event arrives.

The catch-up: before a due event is delivered to such an owner (event_order's delivery), every client samples each of
the owner's event-driven SequenceControlUnits at the game time in the simulation (the sample 0x1165ee0, the asset
loaded first as Positional::vfunc622 does), its parts' sets too ([animations+0x30], 0x40 bytes each, on when +0x30
bit 0; sequences at +0 and +0x18: the lights' colour and intensity, 0x116d670 / 0x116d4f0 from the light updates
0x74dc60, 0x74e360). Not covered: an event posted for immediate delivery (PostEvent 0x99a3f0 dispatching at once,
0x99a4e8), which skips the due-event batch; PostEvent is pinned whole by other modules, so no site of it is ours.
The watch's rows tell such a delivery by its frames (0x99a4ed instead of 0x99c3d6).

Self-loop fast-forward (5 Dec): client 2, which had not drawn the bay, caught its loop units up through about 6,500
set-states in one tick (the step from about 29 to 60 ms). A unit whose state's only transition, taken at once and
without a draw, leads back to the state itself and on which no listener waits only repeats that state. So the
iterations wholly before t are skipped: the start is moved by the same additions the sample makes, to the start of
the iteration t falls in, and the cached stage dropped (+0x68 -1, +0x70 0, as the queue does). The result is the
same double on every client.

The verdict, corrected: the sixteen units still took the event on client 1 alone with the bay hold. Their
definition's transitions have triggers but list no event type at +0x70, so the verdict read them as taking no event;
Attach registers the unit's face for 0x1fc (TriggerAnimationEvent, the bay's open/close fence trigger) after every
state with a triggered transition all the same (0x116a185, 0x116a1a4). A transition with triggers now makes the
definition take events, and 0x1fc is among its types. As Attach walks a state, a transition with triggers registers,
and so does every transition without triggers after the state's first such (a bay's fence closed on client 1 alone at
8,780).

6 Dec: the catch-up still missed some of a bay's units (its fences at 7,640 and 8,780 took the event on client 1
alone). So for now a docking bay's and a production module's event-driven units are held again (the lights' cost
above) and the catch-up is off; the keyed picks and the corrected verdict stay.

## The render pass inside a presentation scope (native_gate_anim_clock_present)

Client k's GameRender::Move runs in its slot's presentation scope (pilot_present), where view_ui_scope answers
PRESENT and the listeners' local context answers 0 (a player's own code). Its samples are what client k draws all the
same: the guns' step of 30 Nov at 2,030 ran there (frames up to the node update 0x74ff70). With the switch the holds
count it as drawn; the scope's UI Move and dispatch, where a player's clicks move units on, are not.

## 6 Dec 2026: a sequence at rest (native_gate_anim_clock_rest)

Most sequences asked have played their last stage and have no next state (a SequenceControlUnit with [unit+0x30]
NULL): X4's slot 6 answers 0 and does nothing, and every sampler asks again every step, with the rules above worked
out for each (0.6 ms of a step under this call in the Move walk with three players). Such a sample is now answered 0 at
once, and its answer is not kept in the sequence's cache, whoever samples: which client drew the part before makes no
difference to the simulation's next sample. The one change: a state queued later in the same step by an event is gone
on to at the next sample of that step, not of the step after, on every client alike.

## 28 Dec 2026: a state that an event names begins with the event (perf/sector_owner/stages.rs)

Kit 0523's near23-fly-shot parted at 2,819: a mining drone in a sector everybody works out was put away in 2,814 on one
PC and in 3,079 on the other. X4 names the bay's next state with an event (0x1169dd0) and asks the unit to go on (slot 6),
which refuses while a stage of that same state is still in the sequence's list, also when it ended long ago. The next
sample then goes on, and this module sets the thread's time to the end of the list for that: the storing began 13.4 s
in the past and was over at once. On the other PC the bay had played something else last and stored from the event on.
What a bay has played last is each PC's own once its sector had an owner. In games without owners it happens too, alike on
every PC (plain20-none: two of 17 drones, 19 and 88 seconds back). Now what has ended goes out of the list first, in the
two pick calls' stubs, when the picked state's stage is in it; X4 then goes on with the event. The stub hands on X4's own
word that a second pick may follow (r14), for a first pick that is passed over must leave the list as it is.

## 28 Dec 2026: a ship's undocking, heard of a step apart

Two games of the same scene (a busy save, player 1 on a big station; r6-sj-dock-0296f4-t1, sj-dock-0296f5) parted in
the floor plans alone: a small ship at its dock undocked, and its plan was asked for in step 2,945 on one client and
2,944 on the other, 3,082 and 3,081 in the second game. Everything before was alike, and so was the step the event was
served in (2,868; 3,017). Reading: the undocking posts a TriggerAnimationEvent and waits with a CockpitStateListener
(0x7dd430). The event's state is put behind what the running state has left, and only when everything queued is over
does it begin at once (0x1165930); the listener's AnimationTickedEvent is posted for the end of all of it (0x1169a90,
0x1165dd0). A ship at its dock is in a state that goes on to itself. Nobody waits on it and a ship's units are not
held, so on the client that draws the ship the pictures repeat that state, and at the event an iteration is running;
on the other it was over long ago. The listener's answer differs by the rest of that iteration, here less than one
step, and the new floor plan (0x116e230 -> 0x75b440) is asked for a step apart.

Holding ships' units too would stop what a client sees of them. So the catch-up of 5 Dec is on again, for exactly this:
before a due TriggerAnimationEvent is delivered, every client samples each event-driven unit of its owner at the game
time (X4MP_ANIM_CATCH_UP=0: not). The clock makes every iteration begin where the one before ended, so a client that
drew the ship and one that did not come to the same start, the same state and the same registrations. Owners whose
units are held (weapons, bays, production modules) are left out: they are alike already.

The self-loop fast-forward now knows the ship's case: other transitions of the state may have triggers (they only
register the unit's face, which a state that repeats itself keeps), a listener may wait for another state than the one
repeated, and of a queue of several stages only the last repeats: X4's own sample takes the queue to its end first.
ANIM_CLOCK catchups= counts the events, caught= the units, forwarded= and skipped= what was not walked through.

## Pins, failures, Linux

The arming refuses unless the sample function with its original site bytes, the control unit's slot 6, the set-state
and the stage queue match. Installed before the snapshot load (CAS of the five bytes and the two pick calls); every
gate tick checks the sites (stop 249, why site_lost / pick_lost); the stop restores by CAS. No Linux twin: the play
overlay sets the three switches false for Linux players.

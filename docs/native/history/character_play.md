# Character play: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/render/character_play.h`. The first study:
reports/LOCKSTEP-ON-FOOT-20261101.txt, section 15. Newest last.

## Why (Nov 2026): a wharf patrol's course

At a wharf, the frame word after frame 22 came in three classes per process (A two draws more than C, B one more),
and the class decided a patrol's course. With the draw watch on (draw_watch, frame mode) all 8 clients were class A,
with identical rows: 151 frame-level draws in frame 22. Three of them were a body starting an animation:
NPC::Move 0x6bc420 -> BodyClass::Move 0x380dd0 -> 0x37b6b0 -> slot 17 of the character manager (the static object
0x31bf8d0, vtable SCharacterBaseClass 0x2c90ac8; entry 0x2c90b50 = 0x129fc80) -> SCharacterInstance play 0x12a4ab0
-> Random::FloatState on TLS+0x318 (0x12a4caf, the start offset).

Slot 17 first gets the character instance through slot 15 (0xe68970): AssetManager::GetAssetIntern(*0x391bd78,
character, 0, 1). During play that call never loads (shape_order): a file the loader thread has not finished is
queued and NULL comes back, and slot 17 returns 0: no play, no draw, no animation event (0x37be06). The play asks the
same for the motion; a missing motion is queued with a draw of its own (0x12a4d20, FloatState at 0x12a4e76). So the
number of frame-level draws of a frame depended on the loader thread's progress against the MoveWorker: the class.

BodyClass calls slot 17 at 0x37bcd5, 0x37bf60 (in 0x37b6b0) and from StartSequenceAuto 0x37e6e0 / 0x37ec10
(0x37e92b, 0x37ef28); every call goes through the one vtable entry. The watch made the MoveWorker slower (an
exception per store to the word, about 2260 per frame), so the loads finished first on every watched client: all
class A.

## 'sync' and 'observe'

'sync': slot 17's vtable entry points at a wrapper (data only, no thunk). On the MoveWorker in admitted frames an
asset that is not resident (the character, then the motion) is loaded through the engine's synchronous load before the
original runs (GetAssetIntern's r8b=1 path, bounded, as shape_order 'sync' does: queue 0x14bb1d0 with 0x21 under the
lock 0x6b60ec0, wait on the loader's semaphore *0x6b60ee8), so the play happens the same way on every client. The
original runs with TLS+0x318 keyed, the caller's word put back afterwards (also when an exception unwinds), so its
draws never reach the frame word. Other threads, boot frames and loading pass through.

'observe' keeps the wrapper without loads and without the key: rows only (draws then counts the play's steps on the
caller's word). CHARACTER_PLAY status per tick, CHARACTER_PLAY_ROW per wrapped call: the keys, residency before
(r resident, a absent, i a key the manager rejects), the loads (l loaded, u ended without the asset), the result,
the words.

Stop reason 188: the entry or the object no longer ours, a pin change, a load that does not end within CPLAY_WAIT_MS,
an unreadable asset entry, no thread word, or an exception through a wrapped call. The manager object must still
have SCharacterBaseClass's vtable (set by its static initializer at 0x8f090).

## 17 Nov 2026: the key is the caller's word, not the asset handles

Until then the key was (tick, character, motion, the pair's ordinal). The character and motion keys are this
process's asset handles: in a two-client test the same body's play had one character handle on one client and
another on the other (tick 1849, the caller's word equal). So the two clients keyed it differently, the play's
random start offset differed, and every station person's animation ran out of phase from its first tick (one
animation's remaining time 3.07 s against 6.84 s at elapsed 0.03). Their animations then ended at different ticks,
and with them the people's scripts (a dock marshal's cues up to 90 ticks apart: runtime IDs taken at different
ticks). Now the key is the tick, the caller's word and how many plays came from that word before in the tick. The
caller's word is the same on every client: the frame's word, a script's keyed word, or an NPC's own word of the tick
(move_rng).

## 17 Nov 2026: the instance lookup (slot 15)

A body's first animation is not started through slot 17 at all while its character has no instance: BodyClass asks
slot 15 first (0x37af70, from 0x37b6b0) and leaves when it answers none, and it answers none until the loader thread
has finished the character. In a two-client test at a station, of the people created in one tick some started their
first animation a tick later on one client and some on the other (ticks 1848..1850), and stayed a tick apart from
then on. Now, when the lookup answers none in an admitted frame on the simulation thread and the key's asset is
absent, the asset is loaded through the engine's synchronous load and the lookup asked again; a key that did not load
is not tried again in the same tick.

## 29 Nov 2026: keep-alive (native_gate_character_keep)

In a flight one client loaded the same motion six times (52-449 ms each; the longest step of the run, 449 ms), each
time after it had expired from the AssetManager. GetAssetIntern sets an entry's expiry (+0x18) at every access from
the asset's own keep time (its vfunc +0x48) unless the entry's flag +0x20 & 4 holds it, and an expired entry reads
as absent. Now every key this module loaded is asked for again every CPLAY_KEEP_TICKS while it is resident, on the
gate's main thread between steps (the MoveWorker joined), through GetAssetIntern(manager, key, 0, 1) as the
engine's own lookups ask: its expiry moves on and it stays loaded. A key that went absent anyway is dropped. At most
CPLAY_KEEP keys, the oldest replaced. Keys are this process's asset handles and never leave it.

A residency is masked by the sync loads, so a client that keeps an asset and one that loads it again play at the
same tick: a two-client flight with one client keeping and one not stayed in sync with every census equal, and no
working set or private bytes grew beyond the run-to-run spread (about 0.3 GB).

## 2-3 Dec 2026: the near rule (native_gate_character_near, _near_activation)

Solo flights ended about 1 GB of private bytes higher with the synchronous character loads than without them, and a
four-player map hour grew 0.2 GB a game minute a client while the players flew (0.016 parked). On 3 Dec (solo
flights on 9.00, private bytes at tick 5400) all 281 loads of a flight were a station person's activation, at
attention 9, none from its Moves. With no synchronous load at all (native_gate_character_play_noload) X4's own loads
made all 186 asked characters resident as well, and the flight still ended 1 GB lower (11.99 against 13.04 GB): the
cost is a body built with its character at activation, for every person of every station a player passes.

The activation path: SetAttention 0x3d5660 stores an object's new level (+0x1ec, 0x3d56eb) and calls its slot 701
(0x3d5740); Positional's slot 701 0x753480 calls slot 619 (+0x1358, 0x753981) of an object that turns active
(IsActiveAtAttention: 7 or more, so a zone near a player); U::NPC's slot 619 0x6bf470 builds the person's body
(BodyClass at +0x4e0, 0x383cd0), which asks slot 15 for its character (0x37af70, 0x37b01c). Seventeen other callers
of slot 619 run the same body build. While the near rule is armed U::NPC's entry +0x1358 points at cplay_activate: it
notes the NPC as this thread's asking body (an activation inside a Move is the innermost), so the lookup and the
play judge that NPC's level.

'Near' is X4's own attention level of the asking body: its own level, or that of the first object up its +0x70
chain that keeps its own level (+0xd1). Attention comes from every player's view point on every client
(view_points), so it is the same on every client at every tick. A body below the rule's level (the activation level
for an activation, the near level for a Move or a play): the lookup answers none without asking X4 (no load, no
request, its expiry not moved on) and a play is declined without running, on every client alike. At the level or
above, a player's body, or a play or lookup outside an activation and a Move: as before (sync loads). So a person is
built without its character unless a player is in its interior, and gets it in its first Move near a player (9), as
X4 does when its loader has not finished the character at the activation. A character no near body asks for is not
asked for any more, so X4's own expiry unloads it (keep: motions only). Live with activation 10 and near 9: 11.85 GB
at tick 5400 against 13.04 with the rule off, 169 plays as without synchronous loads (the people still animate), the
memory falling again once the stations are passed.

## 6 Dec 2026: client-local lookups pass

In a three-client test at 150 ms, two ticks took 157-169 ms on client 1 alone: 73 synchronous character loads,
106-109 ms of them from 39 lookups in the render scope (GameRender on the stack: 0x37b01f <- 0x382dec <- 0x6bf40a <-
0x3e6c2e <- 0x751d69, no asking body), while player 1 docked at a station and its view reached the station's people.
What the render asks for is this client's presentation: the other clients never ask, so a load there cannot be what
keeps the simulation the same, and the simulation's own lookups (scope none) still load before they answer. In a
client-local scope a lookup that X4 answers none now returns that answer, as stock X4 does while its loader has not
finished: the person is drawn once the file is in. native_gate_character_view_loads = true restores the loads (an A/B
switch).

## 6 Dec 2026: what a body draws for its looks leaves the simulation's word alone

The runtime-ID word of two clients parted in short bursts (5 Dec: 65 ticks from tick 12,289, put down to wide
drawing then; later 9 ticks from 15,972): two people greeted each other on other ticks on each client. A write
breakpoint on the word inside every NPC's Move (draw_watch) named the last block of BodyClass::Move 0x380dd0
(0x382514..0x382959), after the body's animation picks and before NPC::Move's draw of the next greeting test's time
(+0x5d8, 0x6bc6d7). For a body at attention 9 or more it starts a small animation of its own now and then (0x37c2f0
-> slot 18 of the character manager) and draws the time of the next one (0x382716 -> 0x14de000, stored at the body
state's +0x160). It does so only while the float +0x60 of the character instance's data (instance +0x110 -> +0x230)
is below 8.0 (0x38257a), and only the body's drawing writes that float (0x382a70: 0x3838f2, 0x383a95): each
client's own camera decides. One draw more on one client moves that person's greeting test to another tick there,
unseen until a test ends in a greeting. Slot 18 also starts the lipsync of a speaking character (0x37c640), and draws
when the motion is not loaded yet (0x12a4d20, 0x12a4e76): that too is each client's own.

Now slot 18 (its vtable entry) and the call at 0x382716 (its rel32, to a stub on a private page) run with the
thread's word set to one derived from it and from the tick, and the word is put back afterwards, also when an
exception unwinds. What they start and when stays each client's own look, as in stock X4; what the simulation draws
next no longer depends on it. Admitted frames on the simulation thread only. No other module's pin covers the call's
four bytes.

## 24 Dec 2026: the file that is finished between the answer and the look

People near a player started their first idle one step apart on two PCs (760 on one, 761 on the other), and from
then on played other idles at other steps: the idles draw on words keyed by the step. In 70 games on one test
machine this happened to a few people in most of the busy ones, in the published 0.29.0.3 as well; MOVE_RNG's runtime
and BODY_POSE's greet counts are where it shows first. The PC that starts earlier always has a row for the synchronous
load of that person's character in that step, the later one has none.

The lookup asks X4, and X4 answers none and queues the file on its loader thread (GetAssetIntern 0x14bab90 -> queue
0x14bb1d0, which wakes the loader with a semaphore). A character file that the system still holds in memory is read in
0.2 ms, so the loader can be done before the lookup looks whether the asset is there. It then found it there, took
that for a key it need not load, and passed X4's 'none' on: the body started in its next Move, one step later than on a
PC that had to load the file. Now the lookup asks X4 again when it finds the asset there (late= in the CHARACTER_PLAY
row, each client's own count), so the body gets its character in the step in which it asks, on every client.

## 26 Dec: a failed load names its person

A test game ended by reason 188, `sync_timeout`, and named nobody: a play whose load fails wrote no row, only a
lookup's did. Now the row is written first (`loaded=u`, `result=3`): the person, the character, the motion and the
time waited.

## The C test (presentation/render/tests/test_character_play.h)

native_gate_character_play (presentation/render/character_play.h): the DF2 wharf patrol's class race on a mock
of slot 17 that draws from the thread word only when its character is resident. 'observe' shows two clients
parting on residency alone; 'sync' loads first (the engine's synchronous load: queued with 0x21 under its
lock, the loader's semaphore waited for) and runs the play keyed, so both clients end with the same frame word
and the same draws. Pair ordinals per tick, arguments passed on bit for bit, pass-through (other threads, boot
frames, not installed), fail-closed (load timeout, exception, unreadable entry, no word), loads that end
without the asset, rejected keys, the entry swap, rows and status. Native image: pins, the vtable entry, the
manager object's initializer, slot 17's arguments to slot 15 and to the play, the two GetAssetIntern calls,
the two draws on TLS+0x318 and BodyClass's call sites.

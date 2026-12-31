# Nav octrees: history

The module: `determinism/navigation/nav_octree.h` (before the move `lockstep_nav_octree.h`). Newest last.

## 2026-10-29: spawned ships started on per-PC ticks; 'observe' and 'sync'
In a large battle test with every shape and mass class already closed, the first difference was two spawned frigates
that kept their spawn velocity and started to accelerate and turn at a tick that differed between processes (20 to 24
over 20 traced clients, the two always in the same tick), while two other frigates started at tick 17 on every client.
Positions, shapes, masses, contacts and the scheduling of the engine parameters agreed (the engine parameter event
8 s plus a float state 2 s after creation; the camera cadence fixed by `native_gate_nav_cadence` 'far'). So the start
waited for something that finished on wall-clock time.

What X4 does. AI::NavOctreeCache builds the navigation octrees of objects on its own thread. Object creation asks for
both octrees of an object (flags 0 and 1); a lookup miss asks too. The ID goes into a request set (`+0x310`/`+0x350`,
counts `+0x338`/`+0x378`, under the lock `+0x2e0`) and the semaphore `+0x58` is released. The thread pops the lowest
ID and builds it under the build lock `+0x30`: ObjectNavOctreeBuilder slot 2 loads the object's mesh and sleeps 1 ms
at a time until the loader has it, NavOctreeBuilder makes the octree, and the build publishes it in the cache's maps
under `+0x78` at once (per object ID `+0xe0`/`+0x160`, per root `+0xa0`/`+0x120`). A build returns 0 for an object in
the invalidated sets (`+0x260`/`+0x2a0`). The invalidation fills them (it also drops the object's octrees and pending
requests) and the cache's slot 1 swaps them each frame; the thread then retries after 1 ms. Consumers (DockingBay slot
693, GetDockingApproachPos, Container slot 1104, the pathing) read the maps in their frame through the lookup. So an
octree is there in the first frame that starts after its build finished, which is wall-clock time.

'sync': the two pops and the build call of the thread loop go through stubs. During admitted frames a build waits on
a manual-reset event until the gate's main-thread join (MoveWorker joined, before FrameTick, the point of mt_join).
The join opens the builds, waits until the thread holds nothing it can build (no build running; no popped ID left, or
the popped ID deferred by the invalidated sets) and no request waits, then closes them again. Every octree requested
in frame N is published between N and N+1 on every client, and none appears inside a frame. The battle test passed
with it, but the join blocked up to 0.34 s in the spawn's frame. A three-player start that warped into two sectors at
tick 22 asked for 75 octrees at once, about 0.33 s each on the one builder thread: 'sync' cannot carry that.

'observe' installs the thread-loop stubs without waiting: a NAV_OCTREE_ROW per finished build, with the tick read on
the builder thread (the frame in which the octree became visible), the object's key, the flag and the build time.

Stop reason 137 (136 is the engine refresh module's): a site no longer ours, a changed pin, a join timeout, a full
record or index table. The stop opens the builds and shows every hidden octree before the sites go back.

## 2026-10-29: 'deadline'
The thread builds as natively, but a new octree is visible only from the frame after the join of its due tick (the
request's frame + `native_gate_nav_octree_delay`, default 30), on every client.
- Requests (the creation request's call and tail jump, the lookup miss) open a record (object ID, flag) due at the
  request's tick + delay; a request for an ID that has a record keeps it.
- The new octree of a build with a record is hidden until the record's due tick. A build without a record (asked
  before arming) shows at once. A build whose object was invalidated after the builder popped it is hidden for good:
  it raced the invalidation that drops it natively, and a new request rebuilds it.
- The lookups at their four call sites report a hidden octree as absent: the reference the lookup took is released
  and, when the caller asks for a build on a miss, the request is made as the native miss makes it.
- A build that finds its object's root-keyed octree already made builds nothing; it shows that octree with its own
  record, also when it was hidden for an earlier, invalidated request.
- The join of tick D builds on the main thread every record due by D that the thread has not built (under the build
  lock, so serialized with the thread's builds). An object still in the invalidated sets then moves its due tick to
  D+1: the frames run so far decide that. Then every octree due by D becomes visible.
The pop order (lowest runtime ID) only decides when the thread builds, never when an octree shows. The join waits
only for a late build (an inline build, counted) and, once at the first join, for everything asked before it. The
status's `max_join_us` is the hitch of the frames; that one-time first drain is `drain_us`.

## 2026-10-29: 'agreed'
The same records, hooks and lookups as 'deadline', but an octree shows once every client has built it, agreed through
the protocol 3 input wire, so no join ever builds or waits.
- At each join the records opened in the frame just run get the next indices, in (class, portable key, flag) order.
  At the first join so do the requests still in X4's request sets and the one the thread holds. Records without a
  portable key show natively (counted `local=`).
- Every tick a client reports in its 'octree' input section (20 bytes): W, the first index not built here (built: the
  octree made, or the record dropped by an invalidation), then 128 bits for W+1..W+128. Reports are cumulative, so a
  tick dropped from a full blob loses nothing.
- On admission (every client, identical blobs) an index is agreed when every slot's latest report covers it; the join
  of that tick shows it.
- The receipt `OCT_1|tick|published|agreed|assigned|keys` joins the declared state (keys: a hash of every assigned
  class, key and flag in index order), so diverging requests stop the session instead of drifting.

## 2026-10-29: lookup and invalidation rows
NAV_OCTREE_LOOKUP rows ('deadline', 'agreed'), per frame and aggregated: every lookup of an object whose own record is
pending (miss), every lookup that met a hidden octree (hidden) and every invalidation that dropped a record
(invalidated), with the call site, key, flag, the caller's build-on-miss argument and a count. A hidden lookup does
exactly what the native miss does: null, the reference given back, and the miss's request when asked for. Clients must
log identical rows; the first difference names the consumer. Invalidations of objects without a record are not kept
for the stale check: a test run made about 225 a tick, which would wrap the ring within one long build.

## 2026-10-29: content digest
Two 'agreed' test runs each lost one container transporter by tick 600 in a sector a player entered, while every
lookup row and every published tick agreed; no consumer looked an octree up while it was hidden. The thread builds
from the object's live state (ObjectNavOctreeBuilder slot 1: the children of the thread's view bank and their
transforms), so an octree built at another moment can differ. NAV_OCTREE_ROW carries `content=` (FNV-1a over the
octree: origin, cell size, depth and the 12-byte cells) and `cells=`.

## 2026-10-29: the input snapshot
A test run confirmed different content for the same octree on different clients: two stations, both flags, other cell
counts on every client, while 38 other octrees were equal. The builder's slot 1 reads live, frame-banked state through
the thread's view (TLS `+0x314`): the object's children, their transforms and the part transforms. It reads the
builder only at `+0x10` (the object), `+0x40` and `+0x180` (the flag), and writes only `+0x20..+0x4f` (the bounds) and
the parts vector `+0x188`/`+0x190`/`+0x198` (0x50-byte entries: part data, 8 unused, a 0x40 transform; grown by X4's
append when full). So with `native_gate_nav_octree_snapshot`:
- every request marks its object and flag pending (the request sites are installed for the snapshot in every mode);
- the next gate join (main thread, MoveWorker parked, the same state on every client) runs slot 1 on a scratch builder
  for it, with the object taken by ID and given back and the thread's view set to the builder thread's, and keeps the
  bounds and the parts;
- slot 1 goes through the vtable entry: a captured object is filled from its snapshot (bounds copied, parts appended
  as slot 1 appends them), a pending one waits for the join (builder thread only), anything else runs live, counted;
- an invalidation drops the object's snapshots, and the next request takes a new one.
NAV_OCTREE_ROW carries `snapshot=1` when the octree was built from one. The expensive part of a build (slot 2, the
levels) stays in the background; a join only adds the collections of the frame's requests. Without a nav octree mode
the snapshot runs 'observe'.

## 2026-11-04: hot join (section 55)
A joiner's OCT_1 receipt started empty (0 assigned, the FNV basis) where the session's had 28 indices assigned and
waiting (one slot had never reported). The joiner kept no record, so its loaded octrees showed natively where the
session's were hidden. The saver now exports the index table (next, shown, agreed, keys hash; for every index not
shown its object, flag, assigned tick, agreement and whether its record is live) and the hidden list's keys. The
joiner adopts them: the session's indices and receipt, a record for each live index (built and hidden when its octree
is already there, else requested natively), the session's hidden keys hidden, and no first-join enumeration (its
load's requests show natively, as the session's boot's did). Keys the session held hidden that had no octree on the
joiner at its admission are marked: an octree built for one of them later without a record stays hidden, as the
session's.

## 2026-11-25: a slot nobody plays
A slot whose blob is not its own client's (the relay stands in for it: dropped, a solo session's other slots, absent
before its hot join's handover or after its abort) reports nothing and is not waited for. Until then such a slot held
every octree hidden for good: solo sessions ended with 15 indices assigned, none shown. With the trade station's
octree never shown, X4's autopilot to its dock ended 230 to 470 m in front of the dock (the last leg to the dock's
position needs the station's octree) for slots 1 and 2 alike, and the ship never came within the docking computer's
reach. The same held for every game with an open slot or a dropped player. Status `silent=<mask>`, `unheard=<indices
agreed while some slot was silent>`. Which slots play comes from the input module's slot presence at the blobs'
proposal tick, the same on every client.

## 2026-11-25: a hot joiner's own load
In a session without the battle fixture, with the host at its start beside a large station, the joiner's load asked
for the octrees of the objects it made before the admission. They opened records that the adoption left without an
index, so each build was hidden for good, every lookup asked again (1,598 re-requests and 1,321 builds in 60 ticks),
and nothing near the host had an octree on the joiner where the session's had stood all along. X4's traffic build then
failed on the joiner and succeeded on the session at the join's traffic restart, and the worlds parted. So the
adoption gives those records what the session's boot's octrees have: shown when built, unless the session holds the
key hidden or as an index of its own; one already built shows at once. The session's octrees exist at the save, so the
joiner's first join (after its snapshot capture, so the builder can run) waits until X4's cache holds each of them, at
most `noct_join_hold_ms`. The catch-up waits; nothing in the world moves. A big station takes long: one with 362,000
cells took 39 s on the session's boot and 42 s on the joiner. Status `join_native=records:waited_ms:left`.

## 2026-11-26: the octrees the session shows
The joiner's load had not asked for every octree the session shows. The traffic build looked up a station's flag 0
octree (the session had asked at tick 4, its build a no-op on a root-keyed octree, shown at 13): a miss, then the
joiner's own request, a fresh record with an index the session never assigns (receipt next 7 against 6) and hidden for
good. So the saver also exports every octree it shows (records in state VISIBLE: object and flag, NOCT kind 3), and
the joiner gives each a shown record of its own where it has none, asks X4 for it (as a request with a snapshot) and
waits for it at the first join with the others. Status `join_native=...:added`.

## 2026-12-02: both X4 builds
Addresses and compared code map through the build table.

## 2026-12-03: journal replay
In a journal replay (a test tool) a client's own reports come from the journal, so an index can be agreed before this
client's build of it is done. Client 2's build of a large transporter ended at tick 82 and its index was agreed at 80;
the record stayed hidden for good, the ship's next lookup never came and the input receipt parted at 81. In a played
game a client's own report tells only what it has built. So while replaying, an agreed index whose record is still
requested is built inline first, as the 'deadline' join builds a due record. Status `replay_inline=` (replay only).

## 2026-12-05: a hot joiner's catch-up
A joiner's catch-up replays the session's reports the same way, so an index the session agreed before the joiner's own
build was done stayed hidden on the joiner (shown on the session at tick 9,500). Its lookup at 11,615 asked for it
again and the input receipt parted at 11,616, in every run of a series. From the admission until the handover such an
index is built inline first too; the join module sets the bound.

## 2026-12-24: the approach line of this PC's own player asked too
Two players in one battle, sector loading off: the step check stopped at step 9,279 with only the input receipt apart.
At 9,278 client 2's docking was granted, and in that step client 2 alone asked for the station's octree. X4 asks there
itself: `0x536530`, called by a docking bay's display functions (slots 693 and 695), draws the approach line for the
PC's own player once the bay is theirs, and its lookup at `0x53b82e` has the ask flag set. The ask took place 82 of
the shared list, so from 9,301 on the place 82 meant this station on client 2 and another one on client 1: 'agreed'
then showed a different station's octree on each PC at the same step, one of them 116 steps apart. So it was no wrong
alarm, and leaving the ask out of the receipt alone would have hidden it.

The same as the processing module's route (`0x5797ab`): the one byte of the flag is ours (0) in the modes 'deadline'
and 'agreed'. The line reads an octree that exists and never asks; the ships' own docking and pathing ask as before.
Until something in the world has asked for that station, the line does not bend round it (what X4 draws in the moments
before an octree is built). `view_ask=1` now stands for both places, and both are checked at every step boundary.

Twenty calls of X4 have the ask flag set, and not all of them were read. So the lookup itself (our entry of the cache's
`Get`) now takes the flag away from every ask that comes from this PC's own phases (nav_local_hold's `phase()`: HUD,
menus, view, picture) and counts it: `display_asks=`. The number is one PC's own; what matters is that the list no longer
holds any of them. The step of an agreed click runs inside X4's UI move on every PC, so what such a click asks for at once
is taken away and counted too, on all PCs alike; the simulation's next lookup asks for it.

## 2026-12-24: sector loading, and players who are apart
With sector loading on two PCs whose players are in different sectors ask for different octrees, so an agreement over
one shared list cannot hold. 'deadline' took its place there, and no length of it was right. With 30 steps the join
built the late ones itself: every start and resync of a busy save stood still for 23 to 67 s, until X4's one builder
thread was through the load's 43 to 114 octrees. With 3,600 steps nobody could land at any station in the first minute
after a start, a resync or a first visit: the station's octree was ready after a second or two and stayed hidden.

So with sector loading on the module agrees as it does without, until the players are in different sectors for the first
time. From there on the step check compares no motion any more, and each PC shows an octree at the first join after its
build is in X4's cache, by itself, for the rest of the session: no list, no report, no join that builds or waits. The
probe says so with the payload "apart" in place of the slots' reports, at the same step on every PC. Records and hiding
stay as they are (an octree never appears inside a frame); the keys finished since the last join are kept in a list of
1,024, and after an overflow the join looks through all records. Status `apart=1`.

The receipt stays out of the digest with sector loading on: players loaded in different sectors ask for different
octrees in the 45 steps before the first split shows. The hot join carries one bit (the top bit of the head's agreed
count) for a session that was apart: the joiner then adopts no list, waits for nothing at its first join, and its step
check starts in the short form the others have, also when nobody is apart at that moment.

`native_gate_nav_octree_delay` set by hand still chooses 'deadline' with that many steps there (a test).

## 2026-12-28: the shapes are worked out ahead in every session

`perf/octree_store` works each shape out once, ahead, on threads of its own. It was on with sector loading only. A late
join into a busy save waits for the octrees of everything near the players in the friend's first step: MEASURED on one
machine, 16 of them, 50.6 s with X4's own way and 8.7 s with the store (octree-0296m17-late-off, -late-on-b); 26.9 and
5.2 s on another. 39 octrees compared with X4's own in two games with sector loading off: none different, none refused.
So it is on in every session. The bytes are X4's and the step at which an octree shows is agreed as before, so a PC may
have it on beside one that has it off: the switch is a PC's own now, the host sends it to nobody (hostswitches.py). A
shape the store refuses is worked out by X4 itself and counted in octs_refused= of every PERF_ENGINE row.

## 2026-12-29: a request nobody wants any more was built all the same

Sector sharing, three players on the ring highway (kit 0550f): the step check stopped at 2,470. In 2,469 two PCs made three
police ships of a zone's small traffic, player 2's PC made them in 2,473 and after. X4 begins that traffic when it has the
octrees of all stations there. All three had asked in 2,459, but the running numbers had parted 300 steps before: number
184 was one station on two PCs and the next one on the third, so 'all have number 208' meant two different octrees.

They parted in 2,159, when a player came to a station: two PCs had no octree there with the flag 1 and asked, player 2's had
one. It had worked it out without a record. The status row says it (`unrecorded=0|3|0`), and so do three NAV_OCTREE_LIVE
lines of that PC: three stations, flag 1, in 1,807, 1,856 and 1,863, from the living objects, as no copy was there either.

How that comes about (read in our code): while a sector has an owner, or has just been opened, a request is that PC's own.
When the sector opens without a proof that all have the same, every PC throws away what it has of the stations there. Our
record went, but X4's queue kept the request: only X4's own invalidation takes it out. Where the builder thread was behind
(on a machine with three games by more than 2,000 steps) it came to that request long afterwards, found no record, and the octree
showed at once, on one PC. Before, only a request whose object was invalidated after the thread had taken it was dropped.

Now the key is kept when a record is given up whose request the thread has not taken (`noct_left`, the last 1,024), and the
thread drops the request when it comes to it, unless somebody has asked for the octree again. `sown_ox_left` counts these,
`sown_ox_no_record` the octrees that still come without a record: that one has to be 0 on every PC.

## 2026-12-29: the octrees a sector waits for came last

Sector sharing, three players on the ring highway (loop3-0557x-asks): three sectors were handed over, all PCs found every ship
in them alike, and they opened 1,200 steps later without a proof, for a PC says that it has the same only when it has all
octrees there. The status rows and the rows of the octrees name them: six of the first sector's stations, flag 1, asked for
in steps 142 and 586, shown in 2,725 to 3,217.

X4 has two sets of requests and one thread. The thread takes the set with flag 0 first, its smallest object number first, and
the set with flag 1 when the other one is empty (read in X4's code). With few requests that does not matter. Here the thread
had 104 of them by step 1,640 and was busy all the time, though a thread of `perf/octree_store` worked ahead beside it, so
the other set had no turn. All octrees with flag 1 together took 7 to 12 s of 97 to 139 s.

The second half is ours. A PC's report is the first number it has not built and one bit for each of the 128 behind it. Number
15 had flag 1 and was built just before 3,217; from 2,018 on the PCs had asked for more than 143, and nobody could hear of
those above, built or not. In 2,780 26, 53 and 52 octrees were built and hidden on the three PCs (their own among them).

Now each turn of the thread asks first for the number its PC's report stands on, when that report cannot tell of all behind it,
then for what the sectors lack that wait to open, one with a player in it in front, then for the report's number again when
more than 64 lie behind it, and only then for X4's next one (`nav_octree/turns.h`). For that one pop the set's first node and the other set's count say what we want, under X4's own lock.
The report and the step in which an octree shows are as before, so a PC with this and one without it agree. Counters:
`sown_ox_first`, `sown_ox_oldest`, `sown_ox_short`. An order by the numbers alone was not taken: it would put what a flying ship needs now
behind everything asked for before.

## 2026-12-31: the clock of the last picture

One station's octree had another content on a server than on its three friends in three rounds of three, and the 21 to 29
others of a round were alike (srvgive-1, 0.29.7; the server draws one step in 30, `parked.md`). At last a small ship flew by
that station, and its motion parted.

READING, X4 9.00: since the 24th a child's place comes from the live chain at "the step's time as this thread has it". A
child whose movement controller is a ConnectionMovementController (slot 6, 0xd56340) stands where the connection of its
parent stands (0x74be30, 0x74c2d0), and on an animated part that is the animation's place at the time asked for. The join
runs on the main thread, and X4 sets that thread's clock (TLS +0x300) in one place of a running game: at the start of a
picture (BeginThreadedRenderFrame 0xfa23a0 calls SyncThreadGameTime 0x14b8e20). A step without a picture leaves it where it
was. The controller asks the thread's clock once more itself, so handing over another time is not enough.

So a collection runs at the game's own time (0x6b60e38), which every PC has alike at the join, and the thread's clock is put
back behind it. A PC that draws every step sees no difference: its clock was that time already.

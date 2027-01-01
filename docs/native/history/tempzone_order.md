# Tempzone order: history

The module: `determinism/navigation/tempzone_order.h` (before the move `lockstep_tempzone_order.h`). Newest last.

## 2026-10-29: the pathing pass's temporary zones in a portable order
In two-client long runs two ships warped into new temporary zones at ticks 1990 and 1991 on one client and at 1991 and
1990 on the other. In another run four ships warped at the same ticks on both clients, and from tick 2400 only their
motion differed. Their warps carried time 0 and space 0.

X4's mechanism (9.00, read statically):
- Agent_UpdatePathing and the zone switch run in the pathing batch jobs that RunPass queues on the JobThreadManager.
  Those threads keep TLS game time 0, so everything they post carries time 0.
- An agent outside its zone (more than 50 km from the centre, or its path space and parent differ) asks
  FUN_140785db0(sector, &zone, position, create) for a zone at its position. The lookup only sees zones active in the
  component view the thread reads: with TLS view word 0, the bank the main thread publishes (g_ComponentViewCacheIndex).
- One new temporary zone may wait process-wide: a flag, a zone slot and a critical section. The first job to take the
  lock while the flag is clear asks with create=1. X4's creator allocates the zone at that agent's position and posts an
  AddTempZoneEvent deferred to the sector; the job stores the zone in the slot and sets the flag. Every other agent of
  the pass asks with create=0, finds nothing and asks again in a later pass. RunPass clears the slot before queuing the
  jobs once the zone is active.

So which agent got the next zone, and where the zone was placed, was decided by the job thread that reached the lock
first. Two ships that needed zones far apart swapped ticks. Ships flying together entered one zone at the same tick on
both clients, but its origin was a different ship's position, so their zone-relative motion differed. The zones were
made off the MoveWorker, so the created identities left them unnamed (the ships in them showed parent 0).

'order': before each joined pass is released, the gate does RunPass's clear itself on the MoveWorker (with the same
published view), parks the slot (empty, flag set), so every request of the pass takes the create=0 lookup, and RunPass
then finds nothing to clear. The entry of FUN_140785db0 (its prologue relocated to a thunk) records every lookup from
the two create=0 request sites that finds no zone: sector and position. After the join, with the late splices drained,
the slot is put back. When it was free at the pass start, the smallest request by (sector key, position bits, site) is
granted as the winning job would have: create=1 at its position under the slot lock, TLS game time 0 as on a job, the
TLS random word keyed by (tick, sector key, position) and restored, and the zone stored in the slot while it is not
active. A pending zone still defers every request, as natively. The zone is now made on the MoveWorker at a fixed point
of the frame, so it gets a created identity. A request that finds a zone behaves as natively on either path: the lookup
returns only zones that pass the same active test in the reading view.
Differences left: the creator's lookup reads the MoveWorker's view, and a creating request natively skipped the store
when the agent was still inside its current zone's shape (rare: it is past the 50 km test). 'observe' changes nothing
and logs every create=1 request of a pass (site, thread, sector, position, zone).

Other zone requests (the same day) are counted, never arbitrated: request calls outside a joined pass (outside=), and
create=1 calls of other code off the MoveWorker and the main thread (other_creates=). The image has one such caller:
the region pass's cell generation, reached only from RegionManager::Run. It asks for the zone at a region cell's centre
(cell index times size times 2000 in the sector), so where a zone it makes sits does not depend on thread timing. The
region thread runs one pass at a time, cells in its own order, and native_gate_region_pass 'sync' runs that pass
between the end of a frame and the next gate tick (MoveWorker parked, no pathing pass, slot untouched), so when it asks
is fixed too. Without 'sync' the region pass overlaps the next frame, and its timing is a matter of the region pass,
not of this slot. A test run had other_creates=34 by tick 2 on both clients and no zone created then (the cells found
zones).
other_made counts the calls that return a zone not yet active in the published view (a found zone always passes that
test) and logs a kind=other row for each; other_in_pass counts those made while a joined pathing pass runs, the only
overlap that could race the grant's allocation. A zone made there stays unnamed by the created identities.

Pins: FUN_140785db0 (its tail after the relocated prologue), the lookup, the creator, the active check, the reference
release, both request blocks and RunPass's clear. Every gate tick re-checks the entry and the pins. A failure, also a
slot changed during a parked pass, stops the gate with reason 144. The stop puts a parked slot back and restores the
entry by compare-and-swap; a foreign value stays.

## 2026-11-01: stop reason 144 alone
The transition rows, the other census-zone diagnostic of this class, got their own stop reason 145.

## 2026-11-04: the Linux gate
The Linux gate (`linux/gate_tempzone_order.h`) includes this module with TZ_OWN_PLATFORM: its own sites, slot and view
for its executable, and its own hooks, arming, pins, check, restore, thread context and native calls.

## 2026-11-11: a session default with the inline pathing jobs too
'order' stays on with the inline pathing batch jobs (whose command-list splices are complete either way): a hot join
needs the temporary zones' portable order. Without it a test join had 17 objects more on the joiner at the first step
after the join.

## 2026-11-18: a region cell's zone made twice
In a full mission matrix at tick 13456 the region thread made the same four cell zones twice on one client, in the tick
after a player's ship was put next to a station far away: other_creates 27 against 23, and from the next tick eight
AddTempZoneEvents against four, each with its sector's handler objects. The clients were apart for good, in the runtime
IDs only. A zone the creator made is active only after its AddTempZoneEvent, so a second generation of the same cells
before that finds nothing and makes them again. Whether a second generation comes that early is the region thread's
timing on that client (its kicks: the MoveWorker's at the frame's end, and the resume at a world's load and teardown).
With 'order' the zones this path made are remembered while they are not active, each with a reference, at most
TZ_PENDING of them for TZ_PENDING_TICKS ticks. A create=1 request of other code for the same sector and position gets
that zone, with a reference of its own, and makes none (other_same=). A request for a cell whose zone is active is X4's
lookup as before.

## 2026-11-23: grants by the simulation's zones (native_gate_tempzone_live, off)
A mission sweep split in the runtime IDs only at tick 29918: the watching client noted one request more and granted one
temporary zone more between ticks 29880 and 29940. A replay of the same plan did not split, so it was timing.
The requests' lookup walks the sector's zones of the view bank g_ComponentViewCacheIndex names and takes a zone only
when its view word there has the active flag; the active test makes the same read. That index is written in one place,
on the main thread from X4::FrameTick, once per rendered frame, waiting only for the pathing batches' reader count, so
between two batches of one pass. The MoveWorker's side of the same publish (from UniverseFrameUpdate) rotates its own
banks. A zone joins its sector in the simulation when its AddTempZoneEvent runs (U::Sector::vfunc21, AddZone,
Component::ConnectTo sets its live parent to the sector), and it is in a published bank only after a later main-thread
frame. A client that renders fewer frames per simulation step (a slower window, a catch-up) reads an older bank in that
pass. One of its agents misses a new zone the other client's agent finds, its request is noted, and the grant makes a
second zone. This is proven by reading the code; which zone and agent it was in that run is not known.

'live': the slot is cleared once its zone is in its sector in the simulation (not destroyed, its live parent a sector),
not once this client shows it, and the grant stores its zone by the same test. Every noted request is asked again
against the sector's live zones before the smallest is chosen, on the MoveWorker after the join: U::Sector::FindZoneAt
(the sector's live index and the live containment test Agent_UpdatePathing also uses; the lookup MD scripts use) in the
jobs' context, TLS game time 0, because it stamps the zone's use as the stock job lookups do. A request inside a live
zone of this sector of a kind the stock lookup takes (a zone, not a highway) is left out: the client whose view showed
that zone found it and noted nothing. A request no live zone holds misses in every view, so every client chooses among
the same requests, grants the same one at the same pass and writes the same grant or wait row (n = the requests chosen
from). Not changed: the pass in which an agent enters a zone it finds (each client's view, as natively; the sweep's
replay stayed in sync with about 60 requests apart), an overflowing pass (more than TZ_CANDIDATES requests: not asked),
and a FindZoneAt answer of a skipped kind over a zone the stock lookup would take (kept, counted). A kind=covered row
says every request of a pass was left out (that client's own row). The Linux gate maps neither FindZoneAt nor IsClass,
so it binds no gate.tempzone_live. Left off by default: a live run was still pending.

## 2026-11-27: the table of zones not active yet holds 1024
A test put player 1's ship alone beside a miner in an asteroid field at tick 343. At 346 the region pass made the 55
cell zones around it (identical rows and IDs on both clients), more than the table held (32), so its first 23 had left
it again. One client's region thread asked those cells a second time in the same tick, before the zones were active,
and made 24 of them again (other_made 79 against 55, other_same 33 against 1); the other client's did not. The runtime
ID part was apart from tick 347, the cells' content (Sector::OnAddTempZoneEvent, 791 objects twice) at 350. The table
now holds 1024 zones. An entry that leaves while its zone is still pending is counted (pending_evicted=, a watched key:
a full table is loud).

## 2026-12-02: both X4 builds
Addresses and code literals map through the build table.

## 2026-12-04: region cell zones from a record (native_gate_tempzone_record, on)
The third split of this class, in a live game: the runtime ID digest part was apart from tick 14437 for good, right
after a view point changed sector. other_creates and other_same were equal on both clients, other_made 963 against 964,
and the extra runtime IDs were the creator's on the region thread and its AddTempZoneEvent's objects on the MoveWorker.
This time a cell's centre lay in a zone that one client's published view showed active and the other's did not yet:
X4's lookup found it on one client, and FUN_140785db0 made a new zone on the other. The bank the lookup reads (on a
thread without the TLS view flag) is the one the main thread last published. Whether that publish came before or after
a cell's lookup in the synced region pass is thread timing (render frames, the view cache writers, the region pass as
one reader or one per cell), and it differs between PCs.

The record answers every create=1 request of code off the MoveWorker and the main thread (the region generation, the
image's only such caller). During the synced region pass, with the MoveWorker parked in its frame-start wait, the
answer is, in this order:
1. the zone the simulation has at the cell centre: FindZoneAt (the live index, the live containment test, the stock
   lookup's choice among zones by priority, then distance; it stamps the zone's use with the thread's game time, as the
   stock lookup does for a zone it finds), taken when it is of a kind the stock lookup takes and in this sector in the
   simulation, with a reference for the caller as the lookup gives one;
2. else a zone the region made for this sector and this exact cell centre that is not in its sector yet (made, its
   AddTempZoneEvent not run): that zone, with a reference for the caller (other_same, as since 18 Nov);
3. else a new zone: X4's creator called as FUN_140785db0 calls it (the cell centre with the identity rotation), without
   the lookup on the published view, and recorded with a reference of the record's own.
Every input is the simulation at that step: the live index and parents (written only by the MoveWorker, which is
parked), the record, and the region pass's own requests in its own order. The record is filled by step 3 and emptied of
zones that are in their sector or destroyed only by a synced request and by the sweep on the MoveWorker before every
pathing pass, a fixed point of the step. No client reads a published bank, so no thread timing changes an answer.
Requests outside the synced pass (another thread, or native_gate_region_pass not 'sync') take the old way: the record
answers a cell it holds, in any state, else X4's own lookup and creator. Such a request is not deterministic; it is
counted (rec_unsynced=, the first one's tick and stack in unsynced_at=) and logged (kind=unsynced). The record fails
closed with stop reason 144 (stage record_*): a request without a readable sector ID or position, a creator that made
no zone, a record without room. The table (TZ_RECORD_CAP) is filled to three quarters at most; the 55 zones of one pass
above fit easily.

## 2026-12-04: the region thread waits for the MoveWorker's park
The same live test found 3 to 4 % of the requests ahead of the MoveWorker's park, not the same ones on two clients: the
MoveWorker kicks the region pass at its frame's end and parks right after. The region thread now waits for the park
before its request (mass_traffic's mt_region_synced_now). A park not seen within 20 ms, or a world teardown, counts
rec_timeout= and is logged as a kind=timeout row; the probe writes an ERROR row for every one. rec_waits= and
rec_wait_max_us= show the waits.

## 2026-12-25: the region's zones get their names
X4's region thread makes the cell zones of an asteroid field near a player. A creation off the MoveWorker gets no created
identity (world_created.h), so these zones had none, on any PC. Every client had the same zones, so nothing parted while
nobody joined. A join package names what a ship stands in by that identity: in two late joins of a new game 3 ships stood
in such zones (15 zones made in one step, 945), their movement was told without its space (`nav why=unmapped flags=9`),
their routes not at all (`route why=unmapped`), and two of the three ships were unequal in the first step behind the save.

The record already lets a zone go when the MoveWorker's sweep finds it in its sector, before every pathing pass: a fixed
point of the step. There the zone is noted once more, as a creation of the MoveWorker, and gets its identity with that
step's others, below its sector. A sweep's zones are noted by sector and place, so the region's order does not matter.
rec_named= counts them. rec_nameless= counts zones that joined their sector without a name (no identities recorded, or a
region request took the zone out of the record first): should stay 0 in a session.
NOT PLAYED when written.

Where sectors have owners (the same day): a zone whose sector has an owner while the record holds it keeps no name, on
any PC (rec_owned= counts them, also one that a region request took out first). The event that puts a zone into its sector waits while the sector stands still, so the
owner would name it steps before the others, by another name. And the owner makes zones for its ships in the same sector
and step, which count in the same row of names: another PC's field zone could get the name of the owner's zone. Every PC
marks such a zone while it waits, so one that joins its sector after the hand-over is left out on all of them as well.

## 2026-12-31: one gets a name when a ship is put into it
Where a script puts a ship into such a zone, the PC of the ship gives the zone the name of its place and tells it by a
record (perf/sector_owner/whereto.rs, row 474): without one the ship never came.

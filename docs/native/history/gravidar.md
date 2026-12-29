# Gravidar: history

What was found, and why the code is the way it is. The module:
`src/native/engine/determinism/scripts/radar/gravidar.h`. Newest last.

## 2026-10-27: the radar pass inside the gated frame

X4's MoveWorker publishes the Gravidar's results and kicks its next pass before its admission wait, so the radar pass
ran beside whatever the PC was doing. The gate moves the publication from before the MoveWorker's admission wait to
after it (the call in MoveWorker::Run re-pointed through a thunk), then joins the pass before pathing and AI can
advance. No contact or event is made up: X4's own pass runs, at a fixed point. The fixture actors' radar scan
initialization is aligned (their units' times set at registration to the gated time), and the actors' radar draws
run on a keyed word, restored also on unwind.

## 2026-10-28: every unit keyed

A census found the Gravidar thread making about 1,000 draws per frame from an unseeded per-thread stream (equal
counts, different words). Every unit applied inside a gated Gravidar frame is keyed by its portable saved ID and the
tick; the thread's word is restored afterwards. Units without a saved ID keep the natural stream and are counted as
unkeyed. Since 2026-10-29, with portable created IDs, a created unit is keyed by its created ID, so its draws no
longer depend on the order in which the pass reaches the remaining unkeyed units.

## 2026-10-28: the radar thread's clock

Identical Gravidar events carried due 7.0997 on one client and 7.083 (the load time) on the other. Every thread keeps
its own game-time copy in its TLS block (+0x300), refreshed by SyncThreadGameTime `0x14b8e20` from the global under
its lock; the Gravidar thread refreshed at different moments. The module finds the thread by its X4 name once and
refreshes its copy the same way before each gated frame.

## 2026-10-28: the boot pass

An ungated Gravidar pass while the load completes raced the first gated frame, so one client posted its scan events
at the load time and the other at tick 1, also from boot phase 1, after the save time is applied but before the gate
sees loading. With the time sync armed, the first pass waits. A pass already in flight when the gate admitted frame 1
still posted load-time scan events partly before and partly after tick 1, so the gate waits once for the worker to go
idle when boot phase 3 is entered, before frame 1 runs.

## 2026-10-29: the contact watch (diagnostic)

In a census run a ship got event_object_enemy_found on one client and event_gravidar_has_scanned on the other at the
same tick, and another unit's has_scanned interrupt fired 92 ticks apart: the units' contact sets differed while
every imported and created object still agreed. For up to eight watched saved IDs, each keyed unit apply inside a
gated frame records the unit's sets before the call (old primary and secondary, scan result primary and secondary)
and after it (applied primary and secondary, the two added sets: what raises the found and scanned events). A contact
is written as its portable key or, without one, as its runtime ID marked unmapped: such objects (temporary
components, mass traffic) cannot be joined across clients, only counted. The loading UI reloads the probe, which
repeats the configuration before frame 1, so a slot already armed accepts only its own ID.

## 2026-11-28: the overlap ('early')

gravidar_frame published the gated pass and waited for it before the pathing pass was released: 31% of a test PC's
step's MoveWorker wait after the parallel pathing batches. With native_gate_gravidar_overlap the pass is published at
the same point and joined right after the pathing join, before anything else of the frame runs. Stock X4 runs this
pass beside its pathing pass too. 'early' published where the gated frame publishes, so the pass also ran beside the
MoveWorker's pre-release modules and the route calculator's first phase; three clients of a four-player battle split
at tick 826 with it.

## 2026-12-03: 'pass', 'before', 'after'

'pass' publishes right before the pathing pass is released, so the radar pass runs beside the pathing pass alone; the
previous pass's events then reach the queue after the pre-release modules instead of before them, the same on every
client with the same mode. 'before' and 'after' are diagnostics of the race behind 'pass': the same publish and settle
points, the two passes in a fixed order. 'after' holds the worker's lock from before the publish to the pathing join,
so the woken Gravidar thread waits at its first lock until the pathing pass is done. Two clients of one session, one
in each order, show whether one pass reads what the other writes.

## 2026-12-04: 'shadow'

Publishes where 'pass' does, with the worker lock held over the publish so the pass starts only once the shadow
window is open (gravidar_shadow); the two passes run side by side, the pathing pass reading every radar unit as at
the publish (what 'after' gives). It is the session default.

## 2026-12-06: the pass first (candidate, excluded)

native_gate_gravidar_first publishes the modes at the pass before the route calculator's first drain (0.5 to 0.6 ms a
step) instead of after it. The radar pass then starts that much earlier, and it is what path_release waits for at its
end on 60% of a battle's steps and 76% of a busy save's. What it newly runs beside is the route calculator alone,
while the MoveWorker waits for it: its jobs sweep query shapes through the physics under the physics' lock, search the
nav graph and read the published view caches as a registered reader; the zone groups the radar sort permutes are the
radar worker's own. Off until its live proof.

## The wait

The worker's ready byte is read under its lock, as the worker writes it; between two such reads the wait looks at
the byte without the lock (it only goes from 0 to set when the pass ends) and pauses briefly, instead of Sleep(1) per
look, which held the step up to a timer period past the pass's end.

A step gives the radar thread 30 s (STEP_PASS_WAIT_MS), then the game ends for everybody (reason 62): that is for a
thread that never comes back. 28 Dec 2026: when a whole map is uncovered at once, X4 works out the resource map of
every sector in one pass, and again in the first pass behind each load. Measured in 53 games with such a map: 11 to
25 s; on a rented machine with two more games beside it over 30 s, and the game was over at the same step on both PCs
although the thread had worked all the time. Since then the wait goes on while that thread still works: once the 30 s
are over its processor time is asked once a second, and the wait ends after three askings in a row in which it had less
than a tenth of the time gone by (a full PC may leave it without a processor for one), or 90 s after the step's start
(the relay waits 120 s for a player whose step runs). An ordinary step asks nothing. The pass is the same one, only
later, so the PCs cannot part by it. The GRAVIDAR_OVERLAP row then says
worked=waits/length ms/processor ms. A system that does not tell another thread's processor time (it reads 0: a Mac's
Wine) cannot say whether the thread works: there the wait goes on to 60 s after the step's start, and the row ends in
'untold'.

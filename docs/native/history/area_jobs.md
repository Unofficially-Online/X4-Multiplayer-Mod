# Area jobs: history

What was found, and why the code is the way it is. The module: `src/native/engine/determinism/threads/area_jobs.h`.
Newest last.

## 2026-11-16: the resource areas

The periodic saves of a two-client session that split 47 minutes in showed that the saves of minutes 20, 30 and 40,
all taken while the session still counted as in sync, already differed in one thing: a sector's resource areas (the
mining regions' yield) had their next activation scheduled a few ticks apart on the two clients, in both directions
(`<event event="resourceareaactivated" time="4405.459" .../>` against `time="4405.392"`): one area at minute 20,
four at 30, eight at 40. The world census did not cover those records, so the session ran on; miners then found
different resources, FindClosestResource made a temp zone on one client that the other did not need, and the runtime
IDs parted (the split the relay finally named; the same four allocation stacks under Sector::CreateTempZone in two
sessions).

Mechanism (X4 9.00, static). A sector asks for an area's content through its spatial query request (`0x7801c0`),
which ends by queuing a job on the JobThreadManager (`0x78057a`: QueueJob `0x14bc2d0`, callback thunk `0x7bbc70`,
payload {query object, body `0x77e200`, .., cleanup}). The body runs the spatial query on a job thread and ends by
posting an event on the sector through the deferred post (`0x77e693`: PostEventDeferred `0x99a720`, event vtable
`0x2ba5cd8`). A job thread never syncs its TLS game time, so that event is due "now": the simulation takes it in
whichever tick the job happened to finish before. The sector's handler (`0x7805b0`, through its vtable entry
`0x785170`) then stamps the area with that tick's time (`+0x90`) and posts U::ResourceAreaActivatedEvent with it. A
few milliseconds of job time decide the tick; two clients on one PC, or one of them under load, differ.

The fix: that QueueJob call is answered here and the job runs at once on the asking thread, the way the pathing
batch jobs do (`determinism/navigation/travel_determinism.h`): the callback thunk on the caller's own payload, with
a job thread's TLS context (game time 0, the published view, a random stream keyed by the tick), so what it posts is
there at the tick of the request on every client. With it the saves of minutes 10 to 60 of a session were equal,
and the session passed minute 47. The first arming was refused because nobody had made the slots' near page yet;
the arm makes it now.

## 2026-11-16: the construction sequence

The same session split at minute 61 (like two sessions the night before): the construction ID counter (`0x38f4dd0`,
in the pilot digest's UIBUILD field) stood 7 apart at one tick, with the world's saves equal 49 seconds earlier. One
of the counter's users is the construction sequence generator (`0xd5c6f0`), and the script action
create_construction_sequence (`0xc24970`) either calls it or QUEUES it (`0xc25003`: the same QueueJob, thunk
`0xe77630`, the same payload shape): a station's planned modules then got their construction IDs, and their random
picks, on a job thread at whatever tick it ran. The same answer: the job runs at the request. With both sites a
two-client session ran its 100 minutes in sync (82 area jobs and 25 construction jobs on each client; the saves of
minute 90 equal but for the listing order of the economy log's removed stations, whose IDs agree).

## 2026-11-16: the resource probe

Found by reading every QueueJob call of the image, not seen in a session: a resource probe's scan. The probe asks
through `0x76af50`, which queues at `0x76b288` (thunk `0x7bb5d0`, body `0x76ae40`). The body measures how much of a
resource area the probe covers and posts U::SetDetectedResourceAreaOverlapFractionEvent (vtable `0x2ba5ca0`) on the
sector with the job thread's game time, 0, like the first job: the area's detected fraction changed in whichever
tick the job finished before. It runs at the request as well. The image's other QueueJob calls are physics, pathing
(`travel_determinism.h`), graphics, XML output and the save list's directory scan (`0x9e5fc0`); none of those post
into the simulation this way. Run live with a script op that places a probe at the galaxy's first ore (a probe in a
sector without resource areas asks for nothing): each probe asked for four scans, and both clients ran them at the
request.

Any other job through these calls, or a payload that is not that site's job, is queued as X4 queues it, and so is a
job asked by a thread without the game's thread context. Each site is pinned (the asking block, the thunk, the body)
and goes in alone; a build that differs keeps X4's call.

## 2026-12-02: both X4 builds

Addresses map to the hotfix build through the build table.

## 2026-12-06: deferred area jobs (spikes)

Running the area job at its request put its whole cost on the simulation thread, and so on every client's step.
Spike stacks (`diagnostics/census/sample_profile.h`, stack0=) showed it under a script action (`0xbf6970` ->
`0x7812a0` -> `0x7801c0` -> this call -> the body `0x77e200`): a resource area placed by random tries, each try a
spatial query of the sector's regions (`0x96f9d0`, recursive `0x96fc20`) down to U::SplineTubeBoundary (`0x9728d0`)
and Math::BezierSpline's closest point (`0x14e55f0` -> `0x14e5010`, logf). In three test sessions of two and three
clients six or seven such jobs in 9 minutes made steps of 46-101 ms, and one of 587 ms on every client.

Now the job runs where X4 runs it, on a JobThreadManager thread, while the simulation goes on, and only its result
is placed on the tick. The request at tick T queues it (QueueJob, X4's own job threads, a thunk of ours) with the
same context as before (no synced game time, the published view, the stream keyed by T and the job's place in T).
The body's one post, the sector's event at `0x77e693`, is taken from that thread and kept. At the gate tick of T + 30
(main thread, the move worker joined), in request order, the gate waits for the job if it is still running and makes
that post. So every client posts the same event at the same tick, as the inline run did at T; the sector's area is
activated a second later. A job still running at its release tick is waited for there, on every client that has not
finished it (the post exists only once the body returned; a job that broke off posts nothing), so no client posts
early, late or in part.

What the body reads (9.00): the query object, which the asker `0x7801c0` fills on the simulation thread at the
request (the sector's weak reference `+8`, the resource definition `+0x10`, by value: the candidate entries
`+0x20..+0x30` of `0x110` bytes with their transforms composed at the request, `0x3dde10` / `0x96e220`, and the start
transform `+0x40`); the definitions those name (the resource's region definition `[+0x10]+0x20/+0x28`, the regions'
boundaries: U::SplineTubeBoundary and its Math splines, made with the galaxy, never changed by a step); its keyed
stream and game time 0. Nothing in it reads a live object's state, which is how X4 itself runs it beside the
simulation. The result is hashed (AREA_JOB_ROW hash=: the query's two flags `+0x38/+0x39` and the transform found
`+0x40..+0x80`; q= the raw bytes) so clients can be compared. The six padding bytes between flags and transform are
left out: they hold whatever the heap left, and were the only bytes two clients' dumps differed in.

The body lets its own reference to the sector go after the post (`0x77e6aa..0x77e6ce`); a kept post holds one of its
own, let go the same way at the release.

A save (periodic, milestone, a player's, a hot join's) gets a window: from T - 6 to T a request runs at once and a job
in flight is released at the window's start, so no save holds a job in flight and a joiner starts with none, as every
session client. Since 27 Dec such a request is also answered behind its own step (`areaj_settle`, before the join's and
the periodic save): X4's PostEvent at the step's time, on the main thread, its dice from the request's key. Until then
the answer of a request in step T lay in the save as a waiting `resourcearearespawnjobfinished`. X4 does not save the
query that event speaks of (area +0x98), so its handler (`0x7805b0`) read an empty pointer at the load: such a save ended
X4 at every Continue and Resync, and a late guest at its join. One save in 512 of ours held one. A full table, a refused QueueJob or a job asked outside an admitted frame runs at once as before. A
job that does not end within 30 s stops the gate (reason 259). Off in mixed Windows/Linux sessions (no Linux twin of
the deferral).

## 2026-12-26: a probe's scans off the step

A resource probe has one scan for each resource area of its sector, and the three jobs of 16 November ran at once on the
simulation thread. Only the area job left it on 6 December. In two sessions of the busy save the one probe that a faction's
ship laid out made a step of 55 to 80 ms longer on both PCs, where a satellite, a mine or a laser tower costs 0.4 to 1 ms;
in seven of seven launches of three other sessions the 200 steps with the launch had the longest step of the three
stretches around it (77 to 164 ms against 75 to 159). `inlined=` counted eleven scans a launch, 5 to 7 ms each.

Now a scan in play goes the area job's way: X4's job thread runs it, its one post (`0x76af2d` in the body `0x76ae40`) is kept
and made 10 steps after the request, in the order of the requests; with a full table or outside an admitted frame it runs
at once as before, and one in flight at a save is answered behind the save's step (30 Dec, below; at once until then). X4's call of the post lies across a 16-byte border: its displacement, inside one line of the
cache, is swapped in one go (`probe_scans::post_set`).

What the scan reads (9.00, read in its maker `0x76aaf0`): its own copy of the area's shape (`0x973290`), the two places worked
out at the request, the area's name, and the probe, held by a reference; nothing a step changes. X4's deferred post
(`0x99a720`) drops an event whose source is gone.

What is later: until the event comes the probe says it found nothing, a fifth to half a second of the game. X4 has that wait
too, of no fixed length. Scripts ask a probe for its yields in two places: the mission to find resources, 3 s after the
launch, and the miners' choice of a place to go to.

The switch is `X4MP_PROBE_SCANS` (`1`: on the job threads; off: at once), the host's for every PC, off until the owner of the project says yes. Rows: `probes=at once:on the job threads` in
AREA_JOBS, and an AREA_JOB_ROW with `of=probe` for every scan in play, both ways. Not yet played.

## 2026-12-28: the probes' scans beside the load

The time before the first step of a busy save was measured by call chains (one machine, three loads): X4 builds the
whole save on one thread, 27.5 s of processor time, and 9.7 s of them were the scans of 1,169 probe and region pairs,
8 ms each, run at once since 16 Nov. Six of fourteen saves looked at have no probe. In play a probe put out makes four
scans inside one step.

Now a scan leaves its event where it always was and only the number in it comes later (Rust alone,
`src/native/rust/engine/perf/probe_helpers`). The asking thread does what the body `0x76ae40` does around the work: the
region's size (its table `+0xa8`), nothing for one below 0.0001, the event of 0x28 bytes, and the post, in the same
context and with the same place in the tick as the inline run. The work itself (`0x96f9d0`) goes to X4's job threads.
So the queue holds the same events in the same order, and nothing in the world tells a PC with this from one without
it.

No reader can meet an event without its number. X4 files an event unread (FlushCommandQueue `0x99abe0`) and reads it
by its class's table: slot 2 takes it to the probe (`0x9d4ff0`), slot 5 writes it into a save (`0x9d5020`), slot 0
ends it. Ours stand in front of those three entries (three pointers, no code changed) and finish the scan first, or
drop it with the event; a scan nobody has begun is worked out by the one who needs it, and so is one whose thread has
not come back after two seconds, so a job thread that never comes costs time and nothing else. Behind every step what
is left is finished, before a save, a package or a digest looks. A scan's object is never freed and keeps its
reference to the probe: X4 queues it with the cleanup word of the payload (`+0x20`) at 0, so it did both before as
well, and nothing is let go here either.

The addresses are read out of the pinned body, so there is no new one. `X4MP_PROBE_HELPERS=1` works every scan out both
ways and compares (`pscan_apart=` in PERF_ENGINE must stay 0); 0 is the inline run. Not played yet when this was
written.

## 2026-12-30: the answer after 300 steps, and at a save behind its step

Everybody stood still now and then where a resource area looks for its next place. Measured in a game of three on one
machine, step 5,829: the query asked for at 5,799 ran 7.2, 6.8 and 7.7 s on the three PCs' job threads, its answer was
due 30 steps later, and the gate waited 2.3, 2.0 and 2.8 s for it. In 41 logs of players' games (7.1 million steps):
1,380 queries, 23 waited for, 9.5 s in all, five of the games stood once for 0.5 to 2.1 s. Of the 96 queries whose
rows those logs kept half took 12 ms and the longest 2.0 s; never were there more than three within 300 steps.

So the answer is taken 300 steps after the request (6.5 s at 46 steps a second), the same step on every PC. The area
fills some 6 s later than before; X4 alone fills it whenever its job thread is done.

A save must hold neither a job nor an answer on its way (see 27 Dec above). Until now a PC opened a window when it
heard of the save: from T - 6 on requests ran at once, and what was in flight was answered at T - 6. That hung on when
the PC heard of it: one that heard later than T - 6 answered in another step than the others, and two saves close to
each other made one long window, which a player who had just come in did not have. With ten times as long a flight
that would have mattered ten times as often. Now only the save's own step counts (`areaj_save_at` notes it,
`areaj_answer` acts on it): behind step T, before anything is written, every job in flight is waited for and answered
in request order, at the step's time, its dice from its request's key. What is due in step T itself waits for the same
place. A late join's save, a Resync's, the autosave, a player's and a milestone's all go this way, on every PC of the
session, also on one whose own arming was refused; so the save's world and the world that plays on are one. X4's quit
answers them before its own last save as well, and writes none when a search does not end in time (`quit_area_job`).
A session that begins forgets the saves of the one before.

Seen in the row AREA_JOBS: `waits=` (answers waited for, now meant to stay 0), `released=` (answers taken) and
`at_save=` (of these, the ones answered behind a save's step; alike on every PC). In AREA_JOB_ROW `release` - `tick` is
300, or less for one answered at a save; `wait_us` tells every wait, also one at a save. Not played yet when this was
written.

## 2026-12-30, the same night: 600 steps

In a night game on a slow PC (21 steps a second, two clients) five of 13 searches ran for 5.0 to 10.3 s, the others
for less than the 30 steps of then. 300 steps are 10 s at 30 steps a second and 6.5 s at 46: a session at its full pace would have stood for the
rest of such a search. So the answer is taken 600 steps after the request, 20 s and 13 s.

What it does to a save. A save falls into the time between request and answer twice as often as with 300, and answers
at its step whatever is in flight. That costs time only when the job itself still runs, and how often that is does not
hang on the 600: it does when the save's step falls into the job's own length. Then the save's stop is longer by what
is left of the job on the slowest PC: 12 ms at most for half of them, 10.3 s for the longest one seen, asked for in
the very step of the save; 30 s end the session (stop 259) as before. The same holds for a Resync's save and a join's.
`wait_us` in the job's AREA_JOB_ROW says it, `waits=` does not count it.

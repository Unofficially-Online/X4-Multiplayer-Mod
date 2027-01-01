# Spline phase and the route calculator's watches: history

What X4's route calculator does, why it is held to two points of each step, and what its watches measured. The
modules: `src/native/engine/determinism/flight/spline_phase.h` (the hooks and the phase) and
`src/native/engine/diagnostics/watches/spline_calc_watch.h` (the rows and the route queue watch). Newest last.

## The route calculator (X4 9.00)

The calculator thread (`0x1099650`, one FIFO worker) runs `0xec0cb0(request)`. It resolves the request's weak
reference `+0x18` (`0xebdcc0`) and looks up the component of the runtime ID at `+0x28` in the component map
(`0xced70`), so it reads live world state whenever the worker reaches the job: after the request (a pathing update of
one frame) and before the update that consumes it (the next frame's, joined by `native_gate_spline_join_all`). Where
in that interval it runs follows thread scheduling.

The worker pops a request under the queue's lock `0x3d74910`, runs `0xec0cb0`, publishes it (`+0xa8`, under
`0x3d74938`) and only then takes it off the count `0x3d74980`. Both queues are MSVC `std::deque<T*>` (block size 2):
map, map size, offset, size, the size being the count. The worker reads its job at `map[(off>>1)&(mapsize-1)][off&1]`
and pops it only after the job (`0x10997b3`, `0x109986b`). `0xeb6760` (routes, through `0xe4d2c0`) and `0xecc400`
(steering jobs) push at the back under the same locks.

## The watch (7 Nov 2026)

In a hot join test one large ship's single route request at tick 3722 carried the same request on both sides (the
motion watch's request transform, parameters and flags) and yielded control points a few ulps apart on the joiner,
and the clients split at 3780. The calculator is paced alike on the session's clients, not on a joiner that replays
the journal in bursts. The entry hook counts and records only: the first seven bytes (`mov rax,rsp; mov [rax+8],rbx`,
no rip operand) become a jmp rel32 to a stub on our page, and the trampoline replays them and jumps to `0xec0cb7`. A
row: the tick, whether the main thread was inside the gated frame at entry and after the call, the microseconds since
the frame began, the thread, the request's index (`+0x70`) and the portable key of its component.

SPLINE_XFORM (7 Nov): the request's own inputs were equal at 3722 and the route's two inner nodes 1 to 4 ulps apart.
The calculator takes its components' transforms relative to the request's space through `0x3dde10` at `0xec13db` and
`0xec1ebd`; both calls go through our page while the rows are armed. A later run found all 405 transforms of ticks 3715
to 3730 equal. The calculator's obstacle volume (`0xec0800`) is the component's bounds (vfunc `0x14b0`) inflated by the
request's margin, for class 0x62 the box at `+0xd20`; for a station (its vfunc `0x14b0` is the getter `0x7eb460`) the
row adds the struct at `+0xc90` and the box at `+0xd20`.

## The phase (7 Nov 2026, a session default since 18 Nov)

The calculator runs at fixed points of the frame only. Its entry waits until the main thread opens the phase. The path
release opens it twice a frame, before it releases the pathing pass and after it joins it, and waits there until the
queue is empty. Nothing else moves the world while the main thread waits, so every client computes a route from the
same state, and the consuming update finds it published.

Why a default (18 Nov, two clients on one PC, a station scenario, ticks 1700..3200): without the phase 22 of 54 jobs
began 24 to 32.5 ms after their gated frame at a tick period of 33.3 ms, one batch 1.7 ms before the next tick. With the
worker of client 2 held back 10 ms (the test delay) 6 of 54 jobs ran in the next tick on that client and read other
transforms than client 1's; held back 40 ms, 22 ran a tick later and 21 read other transforms. With the phase and the
same 40 ms every job ran in the same tick with the same transforms on both clients. A busy PC is that delay. Neither
delayed run parted in 3,500 ticks: the routes came out alike.

The test delay (`native_gate_spline_calc_delay`, one client's worker sleeps at every job, before the phase's hold)
makes a busy PC at will: without the phase the delayed client's routes read a later world, with the phase the main
thread waits for the delayed worker and nothing changes. The Linux gate's twin of the phase and the delay is
linux/gate_spline_phase.h; GCC inlined the steering job into the worker there, so the job waits after its Unlock call
and the route at its function's entry.

A held calculator past 10 s runs anyway and is counted: the queue is emptied twice a frame, so a hold that long means
no frame ran for that long (a session waiting for a stalled client). Until 18 Nov that also counted a failure, which as
a default would have stopped every waiting client of such a session. A drain past 5 s stops the gate (199).

## Steering path jobs (19 Nov 2026)

The same thread serves a second queue, the steering model's async path jobs. The step `0xec7200` makes one when a ship
that wants to dock has no path pending (`+0x388`) and its path is empty or its retry time `+0x378` has passed: it
fills a `0x60`-byte job and hands it to `0xecc400`, which pushes it on the deque `0x3d749f0` under the lock
`0x3d74998`, counts it at `0x3d74a08` and wakes the calculator. Once the route queue is empty the worker takes the
front job under that lock, runs `0xecc6f0` (it sweeps a query sphere through the world with `0x841500` and `0x841620`
and searches the nav graph with `0x108cc00`, at three radii if it must), publishes it (`+0x58 = 1`, `0x109985b`) and
only then takes it off the count (`0x109986b`). Each later step of the ship tests `+0x58`; the first that finds it set
copies the result into the path `+0x360` and clears `+0x388`.

The route hold stopped the worker before route requests only, so a job ran whenever the worker had nothing else: during
the next frame's pass on one client, after it on the other. In a refit test a police ship retrying its dock at a wharf
made a job every five or six ticks with the same inputs on both clients. At tick 10556 its result came four ticks later
on one client and five on the other, from then the retries ran a tick apart (another timer draw each), the dock rows
parted at 10560 and the world at 10800. Now the job's entry waits for the phase like a route request's, and a drain
runs until both queues are empty. `0xecc540(1)` (OnlineManager::NotifyGameReset through `0xeac1f0`) waits until the
steering queue is empty, as `0xeb67c0(1)` does for the routes, so a reset while the worker is held waits up to the
hold's bound.

## The route queue watch (27 Nov 2026)

A row per phase point that finds work: the point, the two deques' lengths and order hashes (a route by its portable key
and index, a steering job by its inputs: the two points at `+0x10` and `+0x20`, the radius `+0x50`, the flag `+0x54`),
which queue the calculator holds a job of, what the drain ran, and the first 24 keys of each deque. A ROUTE_JOB row per
job with its time, and for a steering job its distance and radius. In a wharf performance take the queues' order was
the same on both clients at all 4,239 phase points, all 7,181 jobs ran at the same phase point with the same key, and
the step's spikes were 56 single steering jobs of 200 to 306 ms each (docs/WHARF-PERFORMANCE.md). An empty deque may
have no map yet.

## The ships' ways in every session's log (24 Dec 2026)

A player's desync of 0.29.0.3: one ship 1.6 cm apart in a single step, turning 0.18 % less on one PC from then on, with
every script, event, random draw, contact and neighbour equal. It fits a way worked out from the same things in another
order (the obstacles' order was put right on 23 Dec, after that build), and nothing in the log could show it.

`ways.rs` (the Rust half, which the library takes) sums up every route job: what was asked (the points before, the space,
the limits), the obstacles by their portable keys in the order X4 takes them, and the points that came out. The row
SPLINE_WAYS has the sums and the last eight jobs by step and ship, at every status step. Two PCs that started together
have the same row; the first unequal part of a job says where to look: `asked` = the ship or its space was apart already,
`around` = the list of obstacles, only `way` = something the calculator read of the world itself. The fourth float of a
point's rows is left out, it is whatever the register held. Obstacles without a portable key count as none, in X4's order.

## The long waits (29 Dec 2026)

In a game of three players on a ring highway the step stood 3.0 s once and 1.4 s once, on every PC at the same step, and
both times the gate waited for this thread. The counts of the whole game (7,426 ways, 7.4 s, the longest 0.67 s) do not
say who asked. So a wait over 100 ms is kept until the next ROUTE_WAIT row has said it (`spline_phase/long_waits`, every
240 steps): the step, how long, how many ways, of how many ships, and the eight longest: ship, object asked about, time,
the ask as one number (the same ask gives the same one), points before and after, obstacles, searches of the nav graph,
their nodes, those that ran into the limit, and the questions for an octree that is there and not shown yet: in that
game `hides` of NAV_OCTREE rose with the waits. The times and the last number are a PC's own, all others are the same
on every client.

## Beside the menus (1 Jan 2027)

A round of four players fell from 50 to 15 steps a second while one player gathered some 570 ships in a sector with other
players in it. 84 in 100 of all routes were asked for there, 0.3 to 1.9 a step, 1.25 ms each on a fast PC, and every step
stood for them: 49 s in 42,300 steps, 3 to 5 ms a step in the worst stretches. X4 alone never stands for a route, its thread
works beside the frame.

`X4MP_ROUTES_BESIDE` (`spline_phase/beside`, off) lets that thread run while the frame thread makes X4's menus and the
picture: from behind the probe's step until right before the job engine, where nothing of the world moves. The next step's
pass takes the routes up as before. 1 waits for them at the new place, 2 does not; both are one simulation and another than
0, so a game's PCs all have the same value. Not in the step whose end is saved for a joiner: that save has no open request.
Row: `rb_steps`, `rb_wait_ns`, `rb_late`, `rb_head` (0), `rb_one_set`. Not played yet.

No ship gets a route later than before (reading): the flight models take a finished one up in their own updates alone, the
Steering step `0xec7200` and the spline step `0xeb7230`, and both run in the path pass. `rb_longest` (1) and `rb_later` (0) say it
in every log, `rb_ways` how many routes went that way.

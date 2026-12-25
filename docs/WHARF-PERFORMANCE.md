# Busy wharf performance (27 Nov)

The scene: the showcase take `wlapse`. Twenty player-owned ships dock and undock in a Terran wharf's hangar, and both
players are docked inside it. Each run was a pair on one PC, both clients in the hangar, the wlapse plan to tick 7,240,
measured from tick 600 on.

| run | tree | ticks/s | step p50 | p90 | p99 | max | steps over 500 ms |
|---|---|---|---|---|---|---|---|
| sync1 | p2-all before 1bd820dc, nav mesh 'sync' | 5.95 | 136.6 ms | 158 ms | 1,065 ms | 4,340 ms | 109 (152 s) |
| async3 | + perf2 (1bd820dc), saved-ID index, nav mesh 'async' | 20.69 | 44.3 ms | 62 ms | 68.8 ms | 352 ms | 0 |
| wharf5 | + anim_clock (27fd8f44), the tile-and-part release model, 'async' by default | 22.65 | 41.6 ms | 47.7 ms | 63.2 ms | 357 ms | 0 |

## What was ours and is fixed

- **Saved-ID lookups (84 ms a tick).** Every tick, the UI replay's fleet receipt asked `pilot_reverse` about each of the 20
  fleet ships. Each call walked the whole identity table: 4,194,304 entries, 64 MB. The table now builds a sorted index
  of (saved, runtime) pairs when it is sealed (`determinism/creation/world_identity.h`), so a lookup is a binary search. The 20
  lookups now take 0.2-0.5 ms a tick (`rp_fleet_us` 223 us mean in async3).
- **Nav helper builds inside ticks (141 s of the run).** With 'sync', X4's interior nav mesh builds ran inside the gate's
  join. Builds of the wharf station took 0.4-14.8 s each. With 'async' (`determinism/navigation/nav_mesh.h`), the build's snapshot (the
  gather, at most 0.3 ms) runs inside the join T. The rest runs on X4's cache thread, and the result is published at the
  join T+K, with K from a deterministic estimate (`native_gate_nav_mesh_model`). Queued rebuilds of the same station are
  merged, and a merged rebuild builds only the tiles near the members' boxes. With 'async', 114 builds ran with 0 stalls.
  Coalescing turned the station's 135 rebuilds into 5. 'async' is the session default from 4418307f on.
  The release model's first fit (100 ms + 70 ms a tile, the wharf only) put another station's first helper 28 s after its
  0.6 s build: a player docked there before it and could not walk. The built-in model is now 150 ms + 1 ms a tile + 70 us
  a tile and part, at 150% (fitted to 136 builds of the wharf and the rooms station). In wharf5 that meant 156 builds, K p50
  8 ticks, and 2 releases that waited on one client, 0.16 s together. Every client agrees on what a build reads: in a
  raw dump of 48 builds (parts2), every float lane of the 5,096 copied entries was equal between the clients.

## What is left (async3, averages over 6,600 ticks, sampler 61,883 step samples)

The median simulation step is 40 ms. MoveWorker's pathing kick (0xef461a, the `ReleaseSemaphore` call the gate's serial
pathing hooks in `path_release`) takes 22.5 ms of it:

| part | ms a tick | what |
|---|---|---|
| join pre | 4.7 | of which the Gravidar publish takes 4.5 |
| join wait | 10.0 | the pathing pass itself, run serially (its jobs 8.0) |
| join post | 7.8 | the SPLINE/STEER phase drain 6.2, the path stamping 1.6 |

The rest of the step: universe_update 9.9 ms, UI 5.9 ms (the probe 1.4), positional_move 3.5, render_cameras 2.7,
zone_move 2.4, ai_director 2.0, physics and Jolt 1.4.

The remaining spikes are about 50 alternating ticks of ~345 ms while the fleet approaches. All of that time is in
`sum_post_routes_us`, the SPLINE_PHASE drain (`scw_phase_drain`, `diagnostics/watches/spline_calc_watch.h`). Over the 60 ticks to
2,580 the drain averaged 49 ms a tick. In the drain, the main thread waits until X4's single calculator thread has
emptied both of its queues: spline route requests, and the steering model's async dock path jobs (0xecc6f0). Each dock
path job sweeps a query sphere through the world and searches the nav graph, at up to three radii. Twenty ships that
want a dock make such a job every few ticks.

## The route drain: proposal (not built)

The nav mesh pattern does not carry over directly. A nav build reads the world only in its gather, which copies
everything by value, so the rest can run while the world moves. A dock path job reads the live world (physics queries
and the nav graph) for its whole length. Running it while the next frame moves the world would make its result depend
on timing. The drain exists for exactly that reason (laptop hunt kg5, 19 Nov).

What keeps the phase's guarantee (every client computes a job from the same world) and still takes the spikes off a
single tick:

1. **A drain with a job budget.** At each phase point, the drain runs at most N jobs, counted (a count, never a time).
   The rest stay queued, in their FIFO order, for the next phase point: the pre-release phase of the next pass, or the
   next tick's post-join phase. Every client runs the same jobs at the same phase point against the same world, so
   the results and the ticks they are consumed in stay equal. This depends on the queue's order being equal on every
   client. It should be, because the serial pathing makes the pushes in pass order, but the order must be checked
   first by hashing the queue's job keys at each phase point. Cost: a dock path arrives some ticks later when many
   ships want one at once. The ships already retry and test +0x58 at every step, so nothing waits on it.
2. **Measure first.** The drain already counts jobs (`scw_phase_jobs`, `scw_steer_calls`) and its longest drain
   (`max_us`). Add jobs per drain and microseconds per job, split into route and steer, to TRAVEL_DETERMINISM. That
   sets N: with ~15 ms a job, N = 3 keeps the drain near 45 ms.
3. **Later, more workers.** Run the drain's jobs on several threads at the phase point, with the world frozen and the
   publishing in queue order. This needs proof that 0xecc6f0 and 0x108cc00 are safe to run concurrently (shared caches
   in the nav graph search), which has not been checked.

The other two items, the serial pathing wait (10 ms) and the Gravidar publish inside the kick (4.5 ms), are the
serialisation that the gate's determinism needs. Overlapping them with the frame is a larger change.

## The route drain measured (27 Nov, run q1b)

The take as above (wlapse to tick 7,240, a pair on one PC) with `native_gate_route_queue_watch={1,7300}`
(`diagnostics/watches/spline_calc_watch.h`): a ROUTE_QUEUE row for each phase point that found work, and a ROUTE_JOB row for each
job. The watch costs nothing measurable: 22.58 ticks/s, step p50 41.9 ms, p90 47.0, p99 64.8, max 361 (wharf5: 22.65,
41.6, 47.7, 63.2, 357). In sync to the end (the one-tick mismatches at 4,257 and 4,260 that every wharf take since sync1
shows), the four census captures equal.

**The queues' order is the same on both clients.** 4,239 phase points found work (4,198 after the join, 41 before the
release). At every one of them the two deques had the same lengths and order hashes (routes by portable key and index,
steering jobs by their inputs), the calculator held a job of the same queue, the drain ran the same jobs in the same
order and left the same. All 7,181 jobs ran at the same phase point with the same key on both clients.

**The spikes are single jobs, not many.** 289 routes (p50 74 us, max 8.7 ms) and 6,892 steering path jobs: p50 30 us,
p90 51 us, p99 0.53 ms, but 56 of them took 200 to 306 ms each, 15.0 s of the take, and those 56 are the 56 ticks whose
drain took more than 50 ms. 55 of those drains ran that one job alone (one ran it and one quick job). 54 of the 56 have the radius 7.95 m (one ship class; the other
two 23.0 m, at 1,493 and 1,495), a distance of 170 to 830 m between their points, and come every other tick in three
bursts (2,491-2,533, 2,613-2,649, 2,998-3,022): one ship asking for its dock path again and again.

Why 300 ms: the job's nav graph search (0x108cc00, its A* loop 0x108f2a0) stops after a wall-clock limit. Its loop reads
QueryPerformanceCounter at every step (0x108f4ab) and gives up when the elapsed time times 1/frequency passes its limit
argument (0x108f4dd, `ja 0x108f9c8`): the result is then -1.0, no path. The steering job passes 0.1 s (0x2cbe6e8) and
searches at up to three radii (r, r/2, r/3) while they fail: three times 100 ms. Every caller of 0x108cc00 passes a
limit: 0.1 s the steering job, the route calculator 0xec0cb0 through 0xebdd10, 0x536530, 0x579520 and 0x8b2a90; 0.01 s
0xa32ff0.

So a per-phase-point job budget cannot take these spikes off a tick: a phase point that runs one such job takes 300 ms.
And the limit is a determinism hazard of its own: in q1b both clients timed out alike, but a search that ends near
100 ms finds a path on a faster PC and none on a slower one (or on a busier moment of the same PC).

## Nav graph searches measured (27 Nov, runs nw1, nt1, ng1)

`native_gate_nav_search='observe'` with `native_gate_nav_search_watch` (`determinism/navigation/nav_search.h`): X4's clock as in stock,
and a NAV_SEARCH row a search with its caller, its steps (the nodes its A* loop took), how it ended and whether it found a
path. Three scenes, two clients each, all in sync; every search off the frame thread (the calculator's) had the same steps
and outcome on both clients.

| scene | searches | found | found steps p50 / p99 / max | no path (graph exhausted), steps max | stock 0.1 s time-outs, steps |
|---|---|---|---|---|---|
| wharf take (wlapse to 7,240) | 8,419 | 1,874 | 0 / 241 / 1,044 | 6,541, 43,787 | 4: 176,131-189,583 (c1), 181,206-187,075 (c2) |
| Terran battle at Mars (`terran`) | 1,138 | 1,020 | 0 / 314 / 1,044 | 118, 8,154 | 0 |
| Envoy battle 22 v 22 (`big`) | 971 | 591 | 0 / 54 / 209 | 380, 14,008 | 0 |

By caller (largest found): 0x8b2a90 1,044 (the same 93 searches in both Mars scenes); the dock path job 43 at r, 505 at
r/2, none at r/3; the route calculator 53; 0x536530 6; 0xa32ff0 (0.01 s) 31; 0x579520 none seen. A search takes about
two steps a microsecond on this PC. The four time-outs (the dock paths of a ship of radius 23 m at 1,493 and 1,495) stopped
after a different number of nodes on each client (176,131 against 182,663 for the same search): the clock, not the graph,
ended them. In this take the 7.95 m ship's 56 three-radius time-outs of q1b did not come: these runs differ from one
another (not between their clients), so a take's spikes come and go from run to run.

## The fix: the nav graph search by a count of its steps (`native_gate_nav_search='steps'`)

`determinism/navigation/nav_search.h`: the search's two counter reads (its start, 0x108f44b, and every step, 0x108f4ab) go to the
gate (their `call [rip+disp32]` points at slots on the gate's page). At the start the thread's step count is reset and its
budget set from the search's limit: 100,000 steps a second of limit, 10,000 for the 0.1 s callers, 1,000 for 0xa32ff0's
0.01 s. Each step answers "no time passed" within the budget and "an age past any limit" beyond it, so X4's own
comparison gives up after the same number of nodes on every PC; nothing else in the loop reads the counter. No search that
found a path in the measured scenes needed more than 1,044 steps; the ones the budget stops end with no path in stock too
(graph exhausted after up to 43,787 steps, or stopped by the clock after ~180,000). The route drain itself is unchanged
(the queues already agree, see above).

The proofs on the merged release line (contrib/ferrite-p2-all f96fdedd), 27 Nov, one pair on one PC:

| run | nav search | ticks/s | step p50 | p90 | p99 | max | steps > 100 ms | drain per tick (mean, p99, max) | in sync |
|---|---|---|---|---|---|---|---|---|---|
| bw0 | stock | 19.01 | 48.3 ms | 67.2 | 76.4 | 293 | 18 | 5.7 ms, 20.2 ms, 203 ms | yes, census equal |
| aw2 | steps | 20.07 | 47.8 ms | 60.2 | 66.9 | 273 | 6 | 3.6 ms mean (TRAVEL) | yes, census equal |
| bw1 | stock (observe), both watches, digest parts | 17.18 | 53.4 ms | 73.1 | 81.9 | 364 | 27 | 6.5 ms, 21.0 ms, 306 ms (17 ticks over 100 ms) | yes, census equal |
| aw4 | steps, both watches, digest parts | 18.28 | 52.0 ms | 65.8 | 77.8 | 456 | 15 | 3.8 ms, 13.8 ms, 21.6 ms (none over 50 ms) | yes, census equal |
| aw3 | steps, digest parts | 19.17 | 50.1 ms | 62.1 | 69.8 | 427 | 9 | (no rows) | yes, census equal |

bw1 and aw4 differ in the nav search mode alone: bw1's 21 stock time-outs (four at r, seventeen at r/2, 160,000 to 180,000
steps each) made 17 drains of about 300 ms; with 'steps' the longest drain of aw4 took 21.6 ms and its longest dock path
job 18.2 ms. The steering jobs took 42.7 s in bw1 and 25.0 s in aw4. The largest steps of aw3 and aw4 (390-456 ms) came
with no drain cost (0-15 ms of route drain in their ticks): they lie outside the route drain, as bw0's and aw2's do.

The largest steps of both (1,229, 1,937, 2,877: 230-290 ms) lie outside the simulation's step (sim_us 40-50 ms there)
and are the same in both; the dock path time-outs at 1,493 and 1,495 (240 ms steps in bw0) are gone in aw2. In aw2 the
budget stopped 4,199 searches; the observe run nw1 had exactly 4,199 searches above 10,000 steps, none of which found a
path (33.6 s of search there; all searches of aw2 together took 48 million steps, about 23 s, against 76 million in nw1). The Terran battle at Mars with 'steps' (at1) was in sync to 3,460 with the
searches equal on both clients; the release check's satellite with two players and 'steps' passed (15 of 15, census at
seven ticks equal).

Of the four wharf takes with 'steps' (aw1 to aw4) three were in sync to the end with all census captures equal. One, with
both watches (aw1), parted at 2,245 (74 ticks, then again from about 3,600): two Terran
fighters of the sector's patrol (0x6ee6d with three of its parts, 0x6f0fd) differ in health and motion in the census at
3,600. Every nav search and every route calculator queue and job was the same on both clients until 4,298, after the split:
the split did not come through the searches. With the same configuration aw4 stayed in sync, and in
aw1 the census's record diff names health and motion of the fighters (health of their parts): a split of their own, not
of the route drain.

# The Terran wharf in Mars (7 Dec, 0.26.3 line)

The report: in 2-player internet games on 0.26.3-pre1 some wharf scenes were very slow. The games' own logs show what
kind of slow: the automatic step rate fell from 45-50 to 20-25 steps a second (20 is its floor) while player 1 sat docked
at or near the Terran wharf in Mars, and stayed at real time (0.95-1.00) outside saves. The slower PC (player 2's, far away)
set the rate in nine decisions of ten. Every save held both PCs 2.6-2.9 s.

## What a wharf costs, phase by phase (`action_tests.py perfwharf`)

A session continued from a save with player 1 seated in its ship 3.5 km from the wharf and player 2 in another cluster.
Player 1 goes through the places one after the other; the step rate is fixed at 30 Hz so the phases compare. Two clients on
the second test PC (four slots in use), 9.00, 150 ms, both X4 sampled from outside (MoveWorker stacks; tools of
the battle profiling work). In sync at all 11,505 ticks, the six world captures equal (run wp2c).

| phase | player 1 | player 2 | simulation ms, client 1 / client 2 |
|---|---|---|---|
| E | 8 km from a station of a quiet sector | another cluster | 24.4 / 24.2 |
| A | seated in its ship, 3.5 km from the wharf | the same | 31.5 / 29.6 |
| D | 20 km from the wharf, the same sector | the same | 31.6 / 28.6 |
| G | 3.5 km out again | the same | 32.5 / 28.4 |
| C | docked at the wharf | the same | 41.1 / 37.0 |
| F | docked | 400 m away | 43.1 / 43.6 |
| B | on foot in the docked ship | 400 m away | 44.1 / 44.0 |

Where the difference goes (ms a step, both clients alike unless said; sampler systems):

- Into the wharf's sector (E to A): the Move tree +1.5 to 2.1, physics +0.9 to 1.2, the rest small. 20 km out costs the
  same as 3.5 km: the cost follows the sector at high attention, not the distance to the wharf.
- Docking (A to C): X4's UI +5.3 (client 1) and +5.7 (client 2), the Move tree +0.8, the region pass +0.4 to 0.7. The UI's
  part is NOT docking's (corrected below, "Shown widget frames"): from game time 2400 s X4's help hints about player 1
  near the wharf showed on both clients, and C came after that time.
- Both players at the wharf (F): scripts +1.3 (MD 0.5 to 1.0), UI +0.6 to 1.3.
- Station people are not the cost: NPC::Move with its BodyClass::Move 0.15-0.4 ms a step in every phase (run wp1).
- Scripts, MD and AI 4.7-5.8 ms and the pathing pass with its join 4.2-5.4 ms in every phase: the universe's, not the
  wharf's.

X4's UI step (slot 6, UI::CUIController::Move) runs once per step on the MoveWorker, inside the step: no drawn frame between
two steps runs it (the render-only and midstep frames run slot 10; the map and fullscreen menus get an extra pass only while
shown, presentation/ui/ui_frames.h). The one double is the target system's scene, which the HUD boxes update again in every drawn
frame (hbox_commit): 0.36-0.5 ms a step. The UI's parts (wp2c, docked): Anark scene updates 6.2-6.4, the Lua frame scripts
1.5-2.6 (of it our probe's FFI 0.4-0.6 and X4's target system 0.05-0.6), the message pump with the HUD's visibility data
0.3-1.4.

## Shown widget frames: what the UI's +5 ms was (runs wp6, wp7, wp8, pc1)

The scene watch (`native_gate_anark_watch=true`, diagnostics/watches/anark_watch.h: X4's two Anark update loops timed per scene and
per presentation, by the presentation's file name) names the UI's cost. With nothing on the screen but the HUD, 2.2-2.7 ms
a step: X4's Lua widget presentation (widget_fullscreen.bgf, the presentation only) 1.1-1.5, the target system 0.3 to 1.0
(more on the client whose player is near the wharf), the crosshair and monitors 0.2 each. Every shown frame of X4's widget
system (a menu, a help box, our chat box) turns on the widget scene: **+4.7 to 5.0 ms a step on that client** on the
second test PC (presentation +2.7 to 3, scene +2), whatever the frame holds (one line or seven; a row per line or one cell
in X4's mini widget system, 7.9 against 8.0 ms); the map +7.7. A frame shown on one client costs the other nothing (pc1:
client 1's chat box and map, client 2 at 2.2-2.5 ms throughout). The cost is once per step, not per drawn frame: the UI
step (slot 6) calls each presentation once per step (60 calls in 60 steps), the frames drawn between steps do not.

Docking was not it. wp6 and wp7 never docked (dock:never, in sync to 8,005 ticks) and still rose by 5-6 ms on both clients
at tick ~6650; wp3d's sampler shows the same rise (UI 2.4 to 9.3 ms a step) at the same tick, 700 ticks before its dock.
wp8 (a read-only look at X4's help queue every 300 ticks, `hint_look`) names it: md/tutorial_global.xml checks from game
time 2400 s every 11-12 s whether player.ship is within 8 km of a build storage (NearBuildStorage, a hint
about docking at a build storage, 15 s) or of a wharf (NearShipyardHint, a near-a-wharf hint, two pages and no timeout:
it stays until it is closed). Both are cues nobody owns, so presentation/ui/menus/md_presentation.h let them show on every client: on
client 2, its player a cluster away, the wharf hint stayed up to the end, +4.7-5.0 ms a step, and a player there has no
reason to close a hint about somebody else. The user's games (player 1 at the Mars wharf for long stretches) had the same
cue. Our own chat box was the other frame on by default: up 15 s after every line, system lines included ("Press / to
chat", every change of the input delay), on every client.

The fixes (both on by default):
- `native_gate_help_per_player` (presentation/ui/menus/md_presentation.h): the help family (show_help, show_help_multi,
  show_help_overlay, remove_help_overlay, remove_help) of a frame nobody owns runs on the client of the slot whose call
  scope is open, else on slot 1's (MD's player is slot 1's entity); skipped elsewhere, as an owned frame's help already
  is. Presentation only: the UI's help queue.
  Live (wp9 against wp8, the same session and plan, ticks 7300-7900, the wharf hint up on client 1): client 2's UI 7.54 ->
  2.24 ms a step (its help queue empty throughout, help=1:2 held), client 1's 7.74 -> 7.59 (its own hint, as before);
  the step gap between the clients (c1 - c2, both under the same load of the PC) 2.2 -> 7.3 ms; in sync at all 8,005
  ticks with four whole-world captures equal.
- The chat box (native_gate_chat.lua): a line shows 8 s and fades 2 s (was 12 + 3), and the input delay's lines go to
  the open box only (`M.QUIET`). A line still cost its client 4.7-5 ms a step while it was up, until 23 December:

The chat lines without a frame (23 and 24 December, `own_lines`, on by default):
- Why any frame costs that much: X4's widget panel keeps two pools of ready-made elements and walks the whole pool that
  is on, in every step. The small one (2 tables of 2 rows) is on while the view holds one menu that asks for no more, as
  X4's top bar in flight; a second menu turns on the full one (170 rows of 13 cells and all the rest), whatever it holds.
  So the mini widget system did not help the chat box: it stood beside the top bar.
- Now the lines are seven cells cloned from the small pool's own, placed where the frame's rows are and written only when
  something changes. While the full pool is on anyway (a menu, a help box, the edit box) they are the frame, as before.
- On foot no menu is open and X4 does not draw the panel at all; the old box asked for the small pool there with its
  lines in row 7 of 2, so no chat line ever showed on foot. An empty frame of one row now holds the panel open while
  lines are up. The frame itself always asks for the full pool.
- Measured (busy save, two players, 60 steps a second, 15 pairs of 120 steps in one game, a line up all the time): the
  frame costs X4's HUD work 3.97 +-0.28 ms (client 1) and 4.18 +-0.33 (client 2) a step more than the own lines, the
  whole step 3.9 +-1.3 and 4.6 +-1.3. Against no line the own lines cost under 0.1 ms in flight, 0.3 on foot (the frame
  there 3.5). In sync in both games. `native_gate_chat={own_lines=false}` or the test op `chat_way` brings the frame back.

Later (measured, not built):
- Any shown widget frame costs the client that shows it, per step: the player's own map +7.7 ms (pc1), a help box or a
  menu 4.7-5.0, and the step's UI part runs inside the step. In lockstep the slowest client sets the step rate, so a
  frame open on the slower PC lowers the rate for every player (on a PC whose steps take 30 ms, +5 ms is one step in six
  of the rate). It never costs the other clients anything (pc1: client 2 at 2.2-2.5 ms while client 1 had the chat box
  and then the map up). The fixes above remove the frames nobody asked for; a player's own menus stay theirs. A UI stride
  (the design note below) is what would halve it while a menu is open.

## Design note: X4's UI beside the step

The UI is 9-14 ms of a docked step (21-27%). It is presentation, but it cannot simply run beside the next step: its Lua
reads the live world through the FFI (component data, positions, orders), not only the published view caches, and the
next step writes that world. What would work, in order of cost:
1. A UI stride when the steps are slow: X4's slot 6 on every second step only while the step rate is below ~30, the
   probe's per-step frame on every step (it would need its own entry: today it runs inside X4's Lua dispatch), the HUD's
   positions still moved in every drawn frame by the HUD boxes. Gain: half the UI, 4-7 ms of a docked step; cost: the
   HUD's texts and states at half the step rate, a click one step later.
2. The appointment rule: at the step's end hand the UI a snapshot of what it reads (its FFI calls answered from a copy),
   run it on another thread beside the next step, and apply its world-changing calls at a later step as the UI replay
   already does. Gain: the whole UI off the critical path; cost: every FFI query the UI makes answered from the copy.

## Saves (the 2.6-2.9 s stop of every save)

Deflate level 1 is in (native_gate_save_level, the files' XFL byte 4) and the hash runs off the step. In the user's games
X4's own save call took 1.82-1.99 s on the host, whose step was late by just that, and the other PC about 0.9 s more: the
stop is X4's save on the slower PC. Of it, X4's single deflate thread is the larger part (zlib level 1 on that save's 381 MB
XML: 1.43 s on one thread) and building the XML the rest. `native_gate_save_gzip` (opt-in) has X4 write the XML raw and
the save's job gzip it on several threads off the step (session/periodic_save.h); on the second test PC, two clients on
one disk, it made the stop longer (3.44-3.49 s against 3.07-3.08 s at level 1) and both clients stalled 4.3 s ten seconds
later while the XML was read, gzipped and deleted, so level 1 stays the default. A raw 381 MB write takes 0.25 s on a
desktop SSD; on a hard disk (150-200 MB/s) about 2-2.5 s, longer than the deflate.

Nothing more is realistic on X4's side: its save call walks the live world on the simulation thread and there is no world
snapshot to run it from beside the next step; a save on fewer PCs does not help in lockstep, where every other PC waits
at the next step's barrier for the saver's inputs (only a peer that plays no slot, a headless server able to catch up
faster than real time, could save alone). What is in instead (`native_gate_save_notice`, on by default): every client
says "Autosaving in 5 s." before a timed save and "Autosaved in 2.8 s." after it, in the log and the open chat box (since
23 Dec 2026 not on the HUD).

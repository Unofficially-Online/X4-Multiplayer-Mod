# Mass traffic: history

What was found, and why the code is the way it is. The module: `src/native/engine/determinism/physics/mass_traffic.h`
(parts in `mass_traffic/`). It joins two background passes, mass traffic and the region manager. Newest last.

## 29 Oct: the mass traffic pass

The network update runs on its own thread, U::MT::MassTrafficUpdateTask::Run `0x8c06d0` (named
"MassTrafficUpdateTask", object `*0x6cf23e0`): MoveWorker::Run kicks one pass after releasing g_semSimDone (`0xef4777`:
under the task lock `+0x60` it clears the ready byte `+0x88` and sets the wake event `+0xa8` when the thread is
parked, `+0xa0`). The pass walks clusters, sectors and zones; per zone it holds g_MassTrafficLock `0x3949b28` and
updates the zone's network (zone `+0x4f0`: `0x82ed50`/`0x82f110` by the camera test `0x83ef20`, then `0x831440`). When
done it sets `+0x88` again under the task lock and parks. U::Zone::Move `0x834950` only TryEnters g_MassTrafficLock
(the call at `0x834c6e`) and skips its traffic sub-update when the pass holds it: the temp-component update
`0x8be450` (materialisation `0x8bfb40` -> component creation, RemoveTempComponentEvent by expiry and camera distance)
and `0x8acd40`.

Neither pass is joined natively: each runs while the main thread publishes the next frame's view caches (FrameTick)
and while the next MoveWorker frame runs, so the frame in which its results are used depends on thread timing.

'sync': the MoveWorker's frame-start wait on g_semSimStart (the call at `0xef45ea`) is counted, so the gate tick (main
thread, before FrameTick) knows the MoveWorker has passed the kicks; it then waits for each synced pass (ready byte
set, read under its task lock), reads its thread's RNG word (the pass's draws from our seed) and seeds it for the
next pass with a lockstep key of the completed tick. The passes then run between the end of frame N and FrameTick
N+1, seeing one view-cache bank and one game time, and the mass traffic pass never holds g_MassTrafficLock while
Zone::Move runs; a failed TryEnter is counted and fails closed (`skipped`: every frame after the first join is
joined). 'observe' keeps the timing: it counts TryEnter
failures and, without waiting, how often a pass is still running at the gate tick.

Patches: the two call displacements (`ff 15 d32`) point at pointer slots on a private page near the image; a
compare-and-swap of the aligned 16 bytes, pinned functions (SHA-256 with our displacements read as the originals),
checked every gate tick (stop 100), restored by compare-and-swap at the stop. No thunk. The same day the player
camera's control state went into the status, because the passes read it: the camera at universe (`*0x3d198f8`)
`+0x3d0`, its mode at `+0x868` and an FNV-1a hash of its local PosRot `+0x590..+0x5d0`, which the control update
rewrites every frame from game and real time (`camera=mode:hash`, '-' without a camera). The stall sample keeps
RIP and up to six image code addresses (below the end of .text) of the pass thread's stack as RVAs.

## 29 Oct: the region manager pass

U::Regions::RegionManager::Run `0xef30b0` (named "RegionManager", object `*0x6cf21e0`, the runnable at `+0x20`)
follows the same protocol: the kick right after the mass traffic one (`0xef47d4`, when the task has work, `+0xf8` or
`+0xfc`) clears the ready byte `+0x140` under the task lock `+0x118` and sets `+0x160` when parked (`+0x158`); the
pass (`0xef2e90`, `0xeea8a0`: region objects such as asteroids around the camera, with draws on the thread's word) sets
`+0x140` again under the lock and parks. A burst of about 104 attention evaluations (objects added in a new sector, 98
asteroids created) came at one tick on one client and the next on the other.

A region pass can take long (0.86 s after a warp, then more than the 5 s limit at the next one, on both clients): the
region join waits up to 120 s (mass traffic 5 s), backing off to Sleep(1) after 2 ms, and a join longer than 1 s
samples the pass thread once (suspend, RIP and the image return addresses on its stack, resume; nothing else runs
meanwhile) and again on a timeout, so a slow pass and a stuck one can be told apart (stall=).

Not covered (reported): the camera inputs of `0x83ef20`, `0x8ab1e0`, `0x8be450` and `0xeea8a0` (cluster, position and
distance of the local camera).

## 30 Oct: the stride

The synced passes run at the end of every Nth frame only (native_gate_pass_stride; 1 when absent, 2 in every
session). The two passes overlap, so the
join costs the longer of them: about 2.7 ms per tick, whichever is joined alone (traffic takes over from region as
the world grows), and a stride on one of them alone would save nothing. Traffic takes its time from the thread's game
time sync at its start (`0x8c083c`), so a longer gap is one longer step. On the other ticks the gate holds both ready
bytes at 0 while the MoveWorker is parked, so the stock kicks (nothing to do unless ready) pass, and gives them back
at the next join, the same ticks on every client.

The join's wait first slept a millisecond per look (30 ms at worst); it now looks without the lock between two locked
reads, with a brief pause, and follows the pass's end within microseconds.

## 26 Nov: a hot join's quiet traffic

A zone's traffic members are in the join save as ships, but only the session's traffic object drives them (its member
tree); on the joiner they loaded as ships of nothing: their motion differed from T+1 and the session's restart at T+2
removed them where the joiner kept them, so the world digest parted for good. So around the save every client keeps
mass traffic off: from T-6 to T+2 (`MT_QUIET_BEFORE`, `MT_QUIET_AFTER`) the traffic pass
is held (as the stride holds it) and Zone::Move switches every network with an object off with X4's own switch-off
(traffic_rows' `tq_check`), which removes the members its own way. The save then holds no traffic members and every
traffic object is off on both sides; after the window X4 switches traffic on again, from the same world on every
client. Present clients set the window at the save tick (`gate.traffic_quiet_at T`, at least 30 ticks ahead), the
joiner at its admission (its tick base). Traffic near the players goes for about 0.5 s at a join.

## 3 Dec: held passes and the world's teardown

A client's Exit to main menu at stride 2 hung X4 for good: the region manager at ready 0, a waiter set, its thread
parked. A held byte goes back as the pass's own park gives it (traffic Run `0x8c07a7`, region Run `0xef317f`): under
the lock the ready byte, and for a waiter (the word at ready + 8) the done event at ready + 0x10. X4's world teardown
`0x9ec1d0` (Exit to main menu, a load) waits for each task that way: ready 0 means a pass runs, so it resets the done
event, sets the waiter word and waits without a limit for the park; a held task has ready 0, its thread parked and no
kick to come. The teardown runs in a MoveWorker slot, and the gate tick that gives a held byte back waits for that
frame to end, so the main thread's frame wait (render midstep, every 16 ms while a frame runs) gives the held bytes
back once the teardown's flag is up (appStateFlags `0x6adf9fc` & 8, set first by `0x9ec1d0`).

## 4 Dec: X4 quits inside a held frame

Both X4 windows were closed in a live game; one X4 stayed alive without a window. Closing the window, Alt+F4 or Quit
end X4's main loop at the WM_QUIT (`0x12ae9de`; WM_CLOSE `0x12af067` destroys the window, its WM_DESTROY posts the
quit), a frame in flight or not. The shutdown `0x1226980` then clears g_MoveWorker's running byte (`+0x30`),
releases g_semSimStart and waits for the MoveWorker's thread without a limit (`0x1226a0a`). The MoveWorker's exit
path (`0xef4897`) sets appStateFlags & 8 and tears the world down (`0xef4940 -> 0x8d2b80 -> 0x9ec1d0`), which waits for each task's park: a pass the
stride held has none to come, and the frame wait that gives it back never runs again. So that wait is the gate's too:
16 ms waits, with the teardown watch between them; it also tells the session that this player left (reason 6). Where
the call is not the expected one (its bytes from `0x12269f4`: `cmp [rsp+0x80], STILL_ACTIVE; jne; mov edx, INFINITE;
mov rcx, [rbx+0x20]; call [WaitForSingleObject]`), mass traffic runs without it (quit_site=0). The hook sits in the
page's slot after the two shared sites'. A give there writes `EXIT_NOTE what=pass_given` to the crash note; the quit itself is no crash.

## 4 Dec: the region thread waits for the park (tempzone record)

The MoveWorker kicks the region pass at its frame's end and parks right after; the pass's first cells could come
before it was counted parked (3-4 % of the requests in one test, not the same ones on the two clients), so the region
thread waits for the park (at most 20 ms, `MT_RECORD_WAIT_US`): every request of a synced pass is a synced request
on every client. `mt_region_synced_now` answers 1 (synced), 0 (not synced, or not the region thread) or 2 (the
region thread's synced pass, but the MoveWorker did not park in time, or a world teardown is under way). There
is no cycle: the MoveWorker does not wait for the region pass on its way to the park; a world teardown does, hence its
flag.

## 4 Dec: the pass threads' view point poses

A crash on the mass traffic thread (`0xe7bc20`) inside the region camera's GetTransformRelativeTo of view point 2:
U::PlayerController's pose at a time (slot 6, `0xd8a680`) takes no lock; every ask that misses inserts into its
time-keyed map (`+0x2a0`, cleared whole by `0xe4d8b0`), and between set times it blends with the asking thread's own clock (TLS `+0x300` minus
`+0x328`). The traffic and region threads are kicked together and both asked view points. The MoveWorker's
ReleaseSemaphore(g_semSimDone) at the end of its frame (`0xef4771`), its last call before the kicks, now copies every
latched view point's pose first (`rc_pose_latch`), at the MoveWorker's game time (which the passes sync to,
`0x14b8e20` at `0x8c083c`), and only while no pass runs (a running pass is not kicked again and keeps the copy it
started with; a held one runs nothing). The pass threads answer from the copy. The site goes through its own slot
of the page by compare-and-swap; its expected bytes are `xor r8d, r8d; lea edx, [r8+1]; mov rcx, [g_semSimDone];
call [ReleaseSemaphore]`. pose_site=0 in REGION_PASS: not installed, the hooks ask X4 as before. The row's
`pose=` is latches/skips/hits/composed/native/other_time/stale.

## 4 Dec: the region pass started by the join

Two live games showed clients running different numbers of region passes: with the stride at 2 every client runs 30
in 60 ticks, and some windows had 31 or 32 on one client. A pass that one client alone runs sees the world at another
moment, and what it generates (cells, their temp zones) is then found on one client and made on the other: the
zone-made-twice class at its source. X4 starts a pass in one way: the ready byte from 1 to 0 under the task's lock and
the wake event (the MoveWorker's frame tail `0xef47d4`; the resume `0x8d3e30` of the world's load and teardown does
the same). Any frame's tail does it while the byte is 1, so an extra frame between the join and the stride frame's
tail started a pass there, then the stride frame's tail a second one.

With native_gate_region_pass_start the byte is 0 from one join to the next, in every frame, so no tail and no resume
starts a pass; the join starts the pass of its tick, with X4's conditions (the task has work `+0xf8` or `+0xfc`, it is
not suspended `+0x144`), the MoveWorker parked, before the traffic pass is waited for, and waits for it as before.
The work flag `+0xf8` is set once by `0xef2e83`, some frames after the world's start; `0xef2e90` clears the removals
`+0xfc`; `0xef32b0` counts `+0x144` up and `0x8d3e30` down; the thread waits on `+0x160` while `+0x158` is set. The
pass runs where the frame tail's pass ran: after frame T, before FrameTick T+1, with the same seed, game time and view
bank; it only starts a moment later. The ticks are the stride's, the same on every client. A pass that began while
the byte was held (the byte 1 again or the thread not parked at the next join) is counted and loud
(started_outside=, outside_tick=): it must not happen. A byte given back by the teardown watch or the render-only
frames' release is no longer held, and the join takes what it finds, as at the first join. Code that asked the byte
whether a pass can run (the region camera's installs) asks `mt_pass_idle`: the byte set, or held here in a frame
where the stride had left it set, so those installs keep their ticks.

## 27 Dec: a late guest's traffic is made of the same things

The window above takes every picture away, and behind it X4 switches the traffic on again on every PC. It did not
switch on the same traffic. In three test games a guest came in beside stations and stood still; 3 to 47 seconds
behind the join the worlds parted, first in the shared random numbers, then in small ships that only one PC had.

A zone's network holds groups: a job's ships or a station's drones, so many of them, from a time to a time. At the
switch-on X4 (`0x8aacb0`) puts the groups in use behind the waiting ones and throws dice for each, in that order
(`0x8a4d80`), and it does not ask whether a group is over. The host's groups and a guest's differed in five ways:

- a save leaves out the groups of jobs (writer `0x8a4540`), so a guest's X4 makes them anew at the load, and the host
  keeps those he has, old ones that are over among them. Those throw dice too;
- their order: the host's comes from what was made and taken up over hours of play, a guest's from the load;
- when they begin: X4 gives a job's new groups "always" in a zone that had none and "now" in one that had some;
- the network's own begin: "always" when a load makes it, "now" when something large arrived in the zone;
- after such an arrival the traffic of before runs out beside the new one. A save keeps that network without groups.

Behind the first common step, T+1, every PC now does the same for every zone and highway
(`determinism/attention/network_groups`, Rust; pins off = nothing is done), while all traffic is off:

- X4 makes the groups of the zone's jobs anew (`0x82d930`, as its job engine calls it when jobs change, `0xf0b870`);
  the host's own marks for that, the engine's (+0x38) and the zone's, are done with;
- a zone's traffic that runs out ends now, by X4's own function (`0x8bb3c0`), and X4 lets it go in its next pass;
- X4's own question decides which groups are over (`0x8a34b0`), and X4's own delete takes them. All others wait to be
  taken up, in one order: by what they are, then by how far they are. Groups of jobs and the networks themselves have
  always run.

The game need not run for this: a guest who joins a paused game has the same traffic, too. The groups of stations and
of trades are in the save; they are only put in order. None of this draws a random number.

Numbers, in the status row: `join_groups=STEP/MODE,zones:N,...` (names in the file's `NAMES`). `join_groups_names`,
`join_groups_states` and `join_groups_others` are sums over all zones and must be alike on every PC; `over` or `moved`
above 0 at the host says that there was something to cure. For tests `X4MP_JOIN_GROUPS`: 0 off, 1 cure, 2 rows only
(the red twin), 3 both. The rows are `JOIN_GROUPS`, one per network behind T+1, and `JOIN_LAUNCH`, one per switch-on
in the 200 steps behind the join, with the groups and the dice.

## The stop

Stop reason 100 (`MT_STOP_REASON`): a site or its page slot no longer ours (`site_changed`, `pose_site_changed`), a
pinned block changed (`block_changed`), a pass past its time (`pass`, `region_pass`), the MoveWorker not back in
its frame-start wait (`worker`), a pass thread or its word not found (`thread`, `thread_word` and the region's), or
a TryEnter skipped after the first join (`skipped`).

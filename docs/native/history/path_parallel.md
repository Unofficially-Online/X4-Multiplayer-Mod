# Parallel pathing: history

The module: `determinism/navigation/path_parallel.h` (before the move `lockstep_path_parallel.h`). Newest last.

## 2026-11-28: the pathing pass in parallel, the inline mode's simulation exactly
With the inline pathing jobs (native_gate_travel_determinism) a modded step spent about a third of its MoveWorker time
waiting for the pathing pass (13.3 of 38.8 ms on a test PC): the inline mode runs X4's 30 batch jobs one after another
on the pathing thread (10.4 ms of job time) while X4's 22 JobThreads stay idle.

The first design ran the batches in parallel, a wingman reading a pass-start copy of its leader's waypoint flag. It was
the same on every thread count in a flight test, but parted at the census of tick 3600 in a battle: 2 against 16
helpers, and as much with the pathing thread alone in batch order against reverse order. The census diff named a
medium ship and six small ships of one zone, a formation, as the travel snapshot of 11 Nov had parted one. A formation
depends on the order of its members' updates beyond that one flag; hence the groups.

What the inline mode's result depends on, and how this mode keeps it exactly:
1. Order between agents. Agent_UpdatePathing runs for every agent of every batch in RunPass's batch order and, inside a
   batch, in UpdateBatch's order from the cursor. Agents read each other through the pathing read banks, which the pass
   does not write, except inside a formation: a wingman reads its leader's waypoint flag, rewritten by the leader's own
   update, and more of it. So the agents are put into groups by union-find over formation links (the Agent's formation,
   its members' vector, the leader first), and every group runs on one thread in the inline order (batch ordinal,
   position). Agents of other groups do not see each other's writes, whatever thread or time they run at.
2. Random draws. An agent with a portable identity draws on its own key (native_gate_actor_rng_all saves the thread's
   word, keys it and puts it back). One without draws on the thread's word, which the inline mode seeds per batch and
   carries from agent to agent. All of a batch's agents without a key join one group, and that batch's word is carried
   from one of them to the next. Without actor_rng_all every agent of a batch joins its batch's group.
3. Events. Every agent gets a command list of its own (UpdateBatch's list argument). Once every group is done they are
   spliced into g_EventCommandQueue in the inline order, under X4's lock: the queue the inline mode leaves.
4. The batch itself. UpdateBatch's count rule (native_gate_path_budget: after N full updates the rest are cheap, a kind
   1 batch keeps its first 101 full), its cursor rotation to the first cheap agent, the barrier count (released at 0)
   and the view cache reader registration are replayed, with the same walk (from the cursor, the sentinel skipped, for
   the member count). After the pass every batch is walked again; a batch whose members changed during the pass stops
   the gate (stage batch_changed), as it would part from the inline walk.
5. The JobThread context: TLS game time 0, previous time 0, view 0, as the inline mode sets it on the pathing thread.
The gate modules inside an agent update (actor keys, path transforms, tempzone requests, warp posters, world identity
caches) were written for stock X4's parallel JobThreads: interlocked counters, per-thread scopes and slabs. So a client
with this key and one without compute the same world, and the key is each client's own choice.

Execution: RunPass queues one PathingBatchJob per batch under the manager's lock and counts them. Here each queue call
is only recorded (the travel module's hook; nothing runs). RunPass then leaves the lock and waits on the barrier
semaphore through `call [WaitForSingleObject]`, re-pointed into a slot of this module's page near the image. There, on
the pathing thread: the walk (tasks, cheap flags, cursors), the groups, H helpers queued on X4's JobThreadManager
(QueueJob with X4's own job thunk and category 1, as RunPass queues), then the pathing thread takes groups itself,
largest first. When every group is done: the splices, the walk check, the cursors, the barrier, then the already
released wait, and RunPass goes on. A helper job that starts after its pass finds its token spent and returns; tokens
are reused only when no helper holds them. The JobThreads stay X4's and the PC's: their number only changes the speed.
A pass the walk cannot lay out (a table too small, a list it could not read) runs as the inline mode runs it, batch
after batch with X4's own UpdateBatch on the pathing thread, each list spliced after its batch (counted inline=, no
stop).

The same day, speed: in a battle of 10,200 agents the walk cost 4.2 ms of the pathing thread per pass, one cache miss
after another. The lists are now walked one node of every batch per round, so the batches' misses overlap. The agents'
keys and formations are read in task order through a pipeline of prefetches PPAR_LOOK tasks apart (the agent's lines,
then its object's runtime ID and formation vector, then the leader, the identity cache entry and the map slot). The map
is sized to the pass, and the schedule is a counting sort by group size.

## 2026-11-29: the key stage shared with the helpers
The helpers are queued before the key stage and claim pieces of 512 tasks of it; the groups follow once the pathing
thread has built them.

## 2026-11-30: a session default, seven helpers
Mixed runs (one client inline, one parallel) stayed in sync on 28 and 29 Nov. A hot join with it stayed in sync for
10,502 ticks, and three clients of a four-player battle capture with it alone stayed in sync, 8 of 8 censuses. The
pathing wait on a busy save fell from 11.2 to 4.0 ms a tick. The hot join's table lists the module as stateless: the
walk is retaken every pass. On the Windows host of a mixed game with Linux players it is off: the Linux gate has no
twin and cannot arm it. It only chooses the threads, so this is not to keep the two worlds equal.

## 2026-12-02: both X4 builds
Addresses and code literals map through the build table.

## 2026-12-05: path_lean
The identity the key stage found is handed to the agent update on the same thread (actor_all's hint), so the update
does not look it up again. A live test with three clients far apart, one checking, one lean, one without, stayed in
sync for 9,940 ticks: 98.6 million identities handed over and compared with the old lookup, none different, and the
parallel part of the pass took 2.06 ms against 2.37 ms.

## 2026-12-06: path_pass and path_stamp
path_pass runs RunPass's own walks over every agent on this module's threads: it calls ppar_pass under the manager's
write lock and gets a last stage of its own (every agent's count once every update is over). path_stamp walks the
navigation stamps in the wait for the pass once the batches are laid out (ppar_lists_event). The walk check now
prefetches the node it is due at 16 steps ahead: the chain's misses had cost up to 1 ms with 19,800 agents.

## 2026-12-06: keyed turns (native_gate_path_keyed = 5, a session default since 7 Dec)
X4 deals new agents round robin to the batches (AssignAgentToBatch: one counter per vector), and the count rule gives
the first N of a batch from its cursor the full update, about every fifth ship per pass in the linear vector's 20
batches of about 500. So which ships moved this step depended on every ship before them in the batch. One ship made or
lost on one client alone moved the cursor of its batch, then, through the counter, every later ship's batch, and within
half a minute the flight of nearly every ship of the universe parted. In 90 splits kept on disk, every one that left
its sector had the agents' count differ first; the ones whose count stayed equal stayed in one sector, even with the
runtime ID word apart for 40 s. With a ship removed on one client alone, three clients far apart: without keyed turns
the split reached 126 sectors in 19 s and all 141 in two minutes; with them one sector after a minute, 14 after nearly
five.

With P a ship's turn is its own. An agent of a kind 1 batch (the far ships' linear flight model: 9,724 of 9,794 agents
in a busy save, about 2,020 of them full a step) with a portable key gets the full update in the steps where step % P
equals mix(key) % P. The key is its formation leader's when the leader is in the pass (a wingman reads what its leader
wrote in the same step), else its own. Any other agent gets the full update every step (the ten kind 0 batches hold a
handful each, all full anyway). No cursor moves, and a group's tasks and the command lists go in the order of the keys
instead of the batches'. Nothing of one ship's update then depends on which other ships exist. A pass the walk cannot
lay out stops the gate, because the inline mode would deal other turns.
P is fixed for the session: a P that followed the number of ships would change every ship's turn at once where two
clients' numbers straddle its limit. X4's deal gives 101 ships of each of the 20 batches the full update, 2,020 a step,
however many there are; at P = 5 that is the same for a game of 10,100 ships.
Tests and diagnostics: native_gate_path_keyed_test = {N, P1, P2, ..} runs steps in turns of N with each P (0: X4's
deal), the same on every client, and PATH_PARALLEL alt= has each one's passes, mean and longest microseconds.
native_gate_path_deal = N (diagnostic, off) appends the pass as dealt every N steps to a binary file beside the census
records: "DEAL", the step, tasks and batches, per batch its kind byte and count, per task its portable key, batch,
place after the cursor and cheap flag.
On the Windows host of a mixed game with Linux players path_keyed is off too (from 7 Dec): the Linux gate has no twin,
and the key is of the simulation, so it must be alike on every PC.

## 2026-12-24: the ships that leave a dock go last (X4MP_UNDOCK_LAST = 2)
"Agents of other groups do not see each other's writes" was not true for one write. Every agent has two copies of its
state, one that all read in a pass and one its own update writes. A ship that lies in a dock holds its place relative
to what it lies in (+0xf60). The update that finds a way for it (its own, +0x6a8, or a waiting one, +0x6c0) turns the
place round to the ship's own frame and copies it into the state the others READ, in the middle of the pass (X4's
0xe93e70, called at 0xe8f250). A neighbour on another thread that asks where that ship is, or how fast it flies, got
the old form or the new one, by which thread was first. Both are the same place, but the old form goes through one
frame more and is rounded once more, so the last bits may not be the same.

Seen in the counters of view_state on two PCs with the same world: walk and walk_vel, the questions for a frame's
parent and its speed, were apart by up to nine after some undockings, in both directions, while every world hash and
both saves stayed equal for fifty minutes. No split is known to come from it; it could make one.

With the switch a ship that lies in a dock and has a way is left out of its group; when every group is done, the
pathing thread runs these ships one behind the other: by key with keyed turns, else in the order of the pass. Every
neighbour gets the old form, on every client, with any number of helpers. X4's two other calls of this kind in the
update are for an object that refers to its own part (X4 logs an error there), and those outside it run on the main
thread between passes. It is a few updates in the steps in which ships leave docks. PATH_PARALLEL has
ul_ships (the same number on every client), ul_passes, ul_most in one pass, ul_us their time and ul_full (must be
0; above it the 8,192 places of a pass did not do and the threads' order decided again: red). 1 only counts. The rule is of the simulation: the host's value goes to every client, and a game with a
native Linux X4 needs 0 on every PC until that gate has it too. The dock group's order check leaves these ships out.

## 2026-12-30: and with no script and no radar beside them (X4MP_UNDOCK_LAST = 3, the default)
2 guards the other ships of the pass. Since X4MP_V3_SCRIPTS=2 X4's scripts run on the frame thread while the pass works,
and since X4MP_V4_RADAR=2 the radar's threads do so past the scripts' begin. Both ask for ships' places, from the copy
that all read. The turn of a ship that leaves its dock writes that copy in two pieces: first the new place, last the
space and the object the place is relative to. Who asks in between puts the new place into the frame of the dock.

Seen once in four games of 0.29.7 (30 December), 140 steps behind a late join: a miner built in a shipyard left its
dock, and the first position its script asked for was (-2760, 228, 599) on one PC, (-2172, 348, 3359) on the other. The
second is the dock's frame times the place that was already the space's, to the metre on all three axes. The miner flew
to another point there, seen by the motion check 55 steps later. 0.29.6.2 has the same two pieces beside the
scripts. Of the 256 functions of the pass only these two (0xe93d70, 0xe93e70) write the copy all read.

With 3 the key stage asks each ship of the pass whether it leaves a dock, before the frame thread goes on. In a step
with such a ship the frame thread joins the radar first and starts the scripts when the pass is over; the ships wait
behind the groups until the radar is joined. A step's scripts beside the pass or behind it are the same simulation (the
off halves of X4MP_AB_OF=v3_scripts), so 2 and 3 are one game but for the fault. Cost: such steps, 2 to 15 in 100 in the
games counted, have no overlap of scripts and pass. The pathing thread waits at most five seconds and gives back its
place among the view's readers meanwhile.

PATH_PARALLEL: ul_alone the steps whose scripts were kept back (the same number on every client), ul_beside ships
updated while scripts ran (0 with 3; with 2 the chances the fault had), ul_late ships the key stage had not seen (0),
ul_wait_us the pathing thread's wait for the radar's join, ul_limit waits that ended at five seconds (0).
X4MP_TEST_UNDOCK_TORN=1 on one PC (test only) makes the moment between the two writes 3 ms long, behind the updates of
all such ships: with 2 the games part, with 3 nobody may be there to see it. ul_torn counts the places held so.

With X4MP_PATH_EARLY no script runs beside the pass; those ships wait there for its radar's search alone. In a game whose
sectors have owners a client may see another client's ship leave a dock in another step: ul_alone and ul_ships need not be
alike there, the scripts' place in the step is no part of the simulation.

## 2026-12-26: the longest job has a row of its own

MEASURED in test games: now and then one pass stands for 0.5 to 1.8 seconds on one PC. The sums said that its threads were
inside their jobs all that time, not which job, and the step's watch says nothing below its own limit. `long_job.rs` adds
to PATH_PARALLEL:

- `long_job=` step : microseconds : groups of the longest job so far.
- `long_part=` the longest stretch of that job, microseconds : groups : ships : key of the first ship of the full update
  that ended it. `0:0` at the end: cheap updates behind the last full one.

One stretch of a second with one ship is that ship's own work, or its thread did not run; the same ship again, or the same
step on both PCs, tells the two apart. Counts only: the clock is read behind each group with a full update, and a job
writes the row's words only when it is the longest so far.

## 2026-12-27: a thread that waits long in a pass sleeps (X4MP_PATH_SLEEP = 1)

MEASURED on a PC with several games at once: a pass that stood for 1.3 seconds on one PC only. Seven looks at its threads,
774 ms apart from first to last: five helpers and the pathing thread ran all the time and only turned (SwitchToThread),
and the one helper they waited for stood ready without a processor the whole time. All of them are tied to the same few
processors (core isolation), and SwitchToThread gives a processor only to a thread that is ready on that very one; Windows
moves a ready thread to a processor that is free, and none was. Players' PCs with one game have not shown it: 29 whole logs,
no pass over 47 ms.

`sleep.rs`: a wait turns for a millisecond as before, then the thread sleeps on a semaphore. The pass wakes the helpers
when it goes to its next stage or has something for them to help with; a helper wakes the pathing thread when it has run
its last piece. A sleeper also looks by itself every 2 ms, so no wait hangs on a lost word. Who waits decides nothing of
the result: the same world with 0 and 1, each PC its own choice. PATH_PARALLEL has sl_on, sl_slept (sleeps), sl_alone
(those the thread ended by itself) and sl_us (their time).

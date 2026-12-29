# Step watch: history

Why the step watch exists, what a STEP_HANG line holds, and how each part came about. The module:
`src/native/engine/diagnostics/watches/step_watch.h` and its parts in `diagnostics/watches/step_watch/`.
Newest last.

## Why (3-4 Dec 2026)

A player's X4 froze for about 26 s inside one step and the relay dropped that player. Nothing on that player's side
said where it hung, because the gate's own log rows come from the Lua UI, which runs on the hung threads. The watch
(4 Dec) runs on a thread of its own and writes into the crash note (x4lan-crash.txt, which every report carries, and
the X4 log beside it).

## What counts as a hang

gate_tick (X4's frame function, on the main thread), gate_original_once and the gate's blocking relay receives mark
where the main thread is: inside X4's frame (the step, a render-only frame, the frame that tears the world down:
`where=frame`), in X4's main loop between two calls of the frame function (`where=loop`), in the gate's own code
(`where=gate`: its periodic or join save, its joins of X4's passes), or waiting for the relay. The wait is not counted:
waiting for the others is the relay's STALL, not this client's hang, and with render frames the wait is render-only
frames, each its own short stretch. Each mark starts a new stretch. A stretch of the threshold or longer is a hang:
STEP_HANG lines at 1, 2, 4, 8, 16 and 32 times the threshold, then STEP_HANG_END when the next stretch began, the gate
waits, or it stopped. Before the first admitted step and during a hot joiner's boot nothing is counted. A periodic
save (about 3 s) is one hang; a session of hours has dozens, hence at most 64 written.

## A line

`tick=`, `ms=`, `sample=`, `at=` (UTC, the form of the relay's STALL and DROP lines), `where=`, `loading=`,
`teardown=` (X4's world teardown flag, the bit with value 8 of the app state flags `0x6adf9fc`), `held=` (mass traffic
and region passes held), the process's memory and page faults, the machine's free memory and load, the process's I/O
and CPU, each watched thread's CPU (a thread that waits adds none), `base_ms=` (when the base of the + figures was
taken: the last poll before the stretch grew), then the main thread's and the UI thread's stacks, innermost first.

## Why it cannot make a hang worse

For a stack it suspends the thread only for GetThreadContext (two system calls; nothing that takes a user-mode lock
runs while it is suspended), resumes it, then walks the stack under SEH with the stack bounds from the thread's TEB. A
hung thread's stack stands still. A thread that runs on may make the walk's upper frames stale, never the process
unsafe. Module names come from the watch's own table, taken at the arm and at each gate start, so naming takes no
loader lock. No game memory is written and no code is patched.

- 4 Dec: a walk that faulted on a stale frame of a thread that ran on wrote a first-chance line into the crash note.
  Since then the crash note stays quiet while the watch reads, the walk ends with `>fault` and `faults=` counts it.

## Teardown samples (5 Dec 2026)

A leaver's X4 ended 4-15 s after the world teardown, the gate had stopped and nothing was written. After a teardown the
watch now writes one TEARDOWN_SAMPLE line per poll with both threads' stacks, whether the gate still runs or not, for
up to 20 s.

## Every thread (8 Dec 2026)

A 55 s step on one client was the shape order's synchronous loads: 204 waits of about 270 ms on X4's asset loader
thread while the process read about 8 GB. Neither stack on the line was the thread that worked. After each STEP_HANG
line the watch now writes STEP_HANG_THREADS (the interval, the thread count, the hard page faults, the eight threads
with the most CPU, and the shape order's view of the loader: queues, synchronous loads and their time, waiting, assets)
and a STEP_HANG_THREAD line with the stack of each of the three threads with the most CPU, up to three more with much
kernel time (Windows counts reads per process, not per thread, so a thread that reads or faults spends kernel time),
and X4's asset loader threads (named 'Asset...', found at each gate start). The thread list is one
NtQuerySystemInformation call into a buffer of the watch's own, so no heap lock is taken.

## Alive though busy (8 Dec 2026)

That 55 s step's client was the host. The relay heard nothing from it for 15 s, dropped it, and the session ended.
From 3 s into a stretch (never the relay's wait) the watch thread now tells the relay once a second, up to 120 s,
NGBUSY with the slot, the tick and the stretch's length (session/leave.h). The relay holds the slot past its stall drop
while these come, up to its own cap, and the others' sync view says whom the game waits for. Nothing simulated reads it.

## Who is waited for (25 Dec 2026)

In stands of 2 to 5 s of the pathing pass the lists above named only the threads with the most CPU: the pass's threads that
went round for another one. The one they waited for slept, so it was in no list. From 1 s into a stretch, whatever the threshold,
one STEP_HANG_STAND row now names every thread the step may wait for (the pathing thread, its helpers, the radar's, the octree's),
awake or asleep, and every thread that is ready without a processor: name:id:state/wait reason:priority:processors:+cpu ms:+switches,
all from one look taken before any stack. A STEP_HANG_WAITED row then gives the name and the stack of each sleeping one whose stack no
other has: helpers without work all sleep in the same place.

A pass that stood 0.2 to 0.9 s, on one PC of a machine with several games, was in no such row. A test game may ask for
shorter stands with X4LS_STAND_MS=250 to 999 (from= in the row says from how many ms on it was written); a player's game
keeps 1,000.

In most of those stands the main thread sat in X4's main loop (where=2) and waited there for the step's own thread, X4's MoveWorker,
which no row named. The row of a test game that asks for shorter stands ends with that thread's stack, step=; a player's row has none.

## This PC waited for the relay (27 Dec 2026)

A player's game stood for 4 to 6.5 s every eight to ten minutes, some 67 times in twelve hours. The relay said each time that it waited
for player 2, and player 2's own logs held nothing: the wait for the relay is no stretch, so the watch leaves it out. A line that is
silent and a PC that stands looked the same. When a wait of 2 s or longer is over there is now one row, written by the watch's thread:

`STEP_HANG_RELAY tick= ms= watch_gap_ms= at= ended= skipped=`

`ms=` is the time the step number stood while the main thread only went round in short pieces, to a poll (250 ms) exact.
`watch_gap_ms=` is the longest time between two polls of the watch: near `ms=` the whole PC (or X4's process) stood; near 250 the PC ran
and nothing came. A row with a small `ms=` and a long gap is a stand in which the step went on before the next poll. When everybody waits
for one PC the others have the row too: whom the relay waited for stands in its log (`HITCH held_by=`), and the steps match by `at=`. At
most one row in ten seconds (`skipped=` counts those between) and 512 in one X4. No address is in it.

## The thread that reads the files (26 Dec 2026)

A step stood for 5 s because X4's asset loader stood, and the loader's own stack showed only that it slept: X4's one file
thread ("Async File Loader") reads for it, and that thread was in no list, as it used no processor either. It is among the
loaders now, so every sample has its stack: in the read or the open of a file (the disk or the system stands), or waiting for
work (nobody asked it). On Proton the line's `io_read_kb=`, `io_write_kb=` and `io_ops=` are always +0, whatever is read
(MEASURED, 1,657 lines): there they say nothing about the disk.

How to read the loader in a stand: `queues=0/2/0/1` are files that wait for it, not files it is reading. Its stack says what it
does: ending at `0x14dc8fc` it is idle and waits for work; ending at `0x14bbe75` it has taken one file and sleeps until the file
thread has read it. A step's own request waits in the last queue meanwhile, so the file that stands is another one.

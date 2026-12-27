# Periodic save: history

Why every client saves the world at the same ticks, and how the save's cost on the step came down. The module:
`src/native/engine/session/periodic_save.h`. Oldest first.

## Saves to start a replay from (16 Nov 2026)

Two idle two-client sessions split near ticks 88,000 and 111,000, an hour in, and a rerun from the start cost that
hour each time. So every client saves at the same tick boundaries while the session runs on. The save is the join
save's: GameClass::Save called at the gate's frame boundary after step T, on the main thread with the MoveWorker's
clock, view and RNG word, after the same checks (the pinned routines, no engine save pending, IsSavingPossible).
There is no side table and no package: the file is X4's own save, `<save folder>/mpsave/s<T>.xml.gz`, with its
SHA-256 in the result.

A save has effects on the world that saved it (the join module carries them to the clients that do not save). Here
every client saves at the same T, so the effects are the same everywhere. A client that could not save says so and
the session runs on; that row then names a difference between the clients. IsSavingPossible's answer is kept as a
code: 8 an animation camera on X4's player (a sit-down or stand-up still playing), 5 no player, 6 or 7 another save or
load running, 9 a cutscene, 10 a conversation.

## Raw saves (4 Dec 2026)

Each save held every client's step 2.9-3.1 s in a playtest (periodic, milestone and player saves alike), nearly all
of it X4's compression of the XML on the main thread. GameClass::Save `0x9f0dd0` reads X4's compresssaves byte once
(`movzx r14d, byte [rip+d]` at `0x9f0f3a`) and hands that copy to its writer `0xa51170` (the .xml.gz or .xml name and
the deflate), which runs inside the call. So the byte is set to 0 for that one call on the main thread and restored
right after; nothing else saves meanwhile. The file is then `mpsave/s<T>.xml`, its SHA-256 the XML's, and the launcher
gzips the collected file at low priority. A byte that is not where the pin says: the save is made compressed.

## Deflate level 1 (4 Dec 2026, a session default)

X4 writes the save through zlib 1.2.11's gz layer (gz_init `0x12d2cc0` calls deflateInit2_ `0x12d5260`, its only
caller; the header says level 6), and the compression runs on one job thread that the main thread waits for. On a
136 MB save (about 700k objects) that thread was 99% busy through a 13.4 s hold, and the main thread spent 45% of the
hold waiting for it. deflateInit2_ picks its level by `cmp edx,-1; mov esi,6; cmovne esi,edx` (`0x12d52b6`, 11
bytes); for the save's call those bytes become `mov esi,L` and a 6-byte nop, restored right after. Level 1 is about
twice as fast as 6 and gives a standard, somewhat larger .xml.gz. Raw wins over a level. The bytes and their writer
live in `session/join/join.h`, which the hot-join save shares.

## The hash off the step (4 Dec 2026)

X4's save is still made at the boundary; the file's SHA-256 and the removal of the older save run on a thread of
their own. The hash read in the step held every client 3.8 s more than X4's raw save on one test PC (6.1-6.5 s
against 2.3-2.7 s): the first open of a freshly written 336 MB file is when the antivirus's real-time scan reads it
(4.3 s for the first read of a new 328 MB file there, 0.25 s for the second, 0.03 s for the 28 MB .xml.gz).

What the clients decide from a save stays on the step's clock: the last arming says 'saved' at the first tick past T
on every client that saved, whatever its job's progress, and a new save can be armed while a job runs. What waits for
the hash reads the job: 'hashing' until the hash is there, then 'done' with bytes and SHA-256 (or 'failed'). The probe
writes its saved rows from that, and the launcher collects a save and offers it to continue only from such a row. A
job that cannot be started (no thread, or eight still hashing) hashes on the step, as before.

## Gzip off the step, opt-in (7 Dec 2026)

In two-player games every save held both PCs 2.64-2.85 s; X4's save itself took 1.82-1.99 s on the host and about
0.9 s more on the other PC. At level 1 X4's one deflate thread is most of it (zlib level 1 on that save's 381 MB XML:
1.43 s on one thread). So X4 writes the XML uncompressed and the job compresses it with the gate's own gzip writer
(`session/join/deflate.h`, half the processors) into the same `mpsave/s<T>.xml.gz`, deletes the XML on a thread at
the lowest priority, and hashes the .xml.gz. The writer's output depends on the XML alone (its 4 MB chunks are
compressed apart and joined in order), so every client that saved the same world has the same file and hash.

The raw XML is several times the .xml.gz while it lives, and a disk that seeks pays more for writing it than for the
deflate. So it applies only to a save folder on a volume without a seek penalty (an SSD) with at least 8 GB free;
anything else saves at the level. Measured live with two clients on one disk and the same 381 MB XML: X4's save took
3.44-3.49 s against 3.07-3.08 s at level 1, and both clients stalled 4.3 s about ten seconds later, at a stand-up's
synchronous loads, while the XML was read, gzipped and deleted. So it is opt-in and level 1 stays the default.

## A question on one player's monitor (26 Dec 2026)

Read in X4's code, not met by a player: IsSavingPossible (`0x9f2510`) answers 10 while the message that this PC's monitor
shows (the messages' manager `0x6cf1798`, `+0x50`) asks its player something, and GameClass::Save (`0x9f0dd0`) asks the same
again before it writes. The codes were noted wrongly above: 6 is an open conversation, 7 one about to begin, 10 this
question. A ship's question comes with a picture, which X4 counts as a cutscene, so every PC answers 9 for it alike. The
question at a furnace, for a player who tows a wreck there, has no picture and is shown to that player alone: their PC would
refuse the autosave that the others make, and a save touches the world that makes it.

So the word is none while we ask and while X4 saves (`src/native/rust/engine/session/save_question`), for the autosave, the
players' saves, a resync's and the one for a joiner, as SETA's conditions already had it. The message stays on the monitor
and can be answered. The save a player makes after the connection is gone (`ticklog.local_save`) asks a second time with the
word taken away for good. PATH_PARALLEL's `save_question=` counts how often a message was held back, twice a save.

## A refused save is tried again by every PC or by none (26 Dec 2026)

Measured on 0.29.4 (a question open on one player's monitor alone): X4 refused that PC's autosave at step 3,265, the other
PC made it, both worlds went on alike for 270 steps, and at 3,535 the refused PC alone prepared its second try
(`save_prepare` hands the missions' owners to X4's scripts): the shared numbers were unlike from 3,536. The question itself
no longer refuses a save (above); any other reason that strikes one PC alone still did this. A refusal is now reported like a
made save, in the `save` input section, whose second number is a duration in ms or, from 0xfd000000 on, how the save went
with X4's code. Every PC applies the reports at one step and decides from them alone: a save that anybody made is not tried
again, one that nobody made is tried again by all, 300 steps behind it; reports applied more than 240 steps behind it change
nothing. The PC that could not make it goes without that one save. The same holds for the milestones' and the players' saves;
only the save after a desync stays each PC's own. Rows: `PERIODIC_SAVE_RETRY`, `SAVE_AGAIN`, on every PC alike.

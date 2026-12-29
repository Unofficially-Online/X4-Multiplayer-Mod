# Anim load: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/render/anim_load.h`. The playtest notes:
docs/PLAYTEST.md "Big battles: an animated part's file loaded before anyone reads it". Newest last.

## What X4 does (static reading, 9.00)

A template part's animation set (MasterAnimatedValue, 0x160 bytes: its name at +0x08, the paths +0x28..+0x30 at
0x100 bytes each, the loaded flag +0x130, the animation file's asset key +0x134) is made when the first instance of
that part initialises its animations: Positional::InitPartAnimations 0x755110 -> 0x880d10 -> 0x1161fe0, cached in
the template part. The making asks AssetManager::GetAssetIntern(*0x391bd78, key, 0, 1) for the file (the call at
0x11620a7):
- resident: the paths are built from it (0x1163c00: keyframes, each path's length from the file) and the set is
  loaded;
- not resident: the paths are built without it (0x1163fe0: no keyframes, a path's length (end-start)/30 from its
  definition) and the set is not loaded.

During play GetAssetIntern never loads (shape_order): the file is queued and NULL comes back.

Every reader of an instance's animated value (an animation timeline, 0x90 bytes, its set at +0x48: the skeleton's
node and joint frames 0x74c2d0 / 0x1165440, the weapon frames, the cache's node transforms 0x74c770, 0x116ba40,
0x11653e0, 0x11654e0) first asks 0x1165340 when the set is not loaded. That asks GetAssetIntern again (the call at
0x116536c) and, once the loader thread has finished the file, rebuilds the paths from it (ReconstructAnimationPaths
0x1163e40) and marks the set loaded. Until then a reader gets the part's rest pose (the set's +0x40 matrix, or path
frames without keyframes) and sequences timed by the definition's lengths.

So when a part's animation goes from rest to its real pose depends on when the loader thread finished a file, and on
which reader asked first. A client that draws the ship asks from its render and cache build at once; one that does
not asks when the simulation first reads the part (a turret's arc check, a door in the nav mesh), a file's load
later.

## 27 Nov 2026: a suspect of a battle split

A suspect of a split in the showcase's observe battle at tick 2,373. The watch of the turret that shot alone showed
its animation set loaded on both clients from its first tick; the split came from elsewhere (ship's ship_ml_*). But
the race is real: in a wharf test 37 sets were made in admitted frames with their file absent (and 132 in the boot
frames after X4's own loading). X4 would have made each without its file and loaded it whenever its loader thread
and that client's first reader came. With 'sync' all were made loaded and no reader ever met an unloaded set. The
cost there: 169 synchronous loads, 0.85 s in all, the longest 265 ms. That cost, and no run needing it, is why it is
an opt-in and not a session default.

## 'sync': three places

- The making's GetAssetIntern call (0x11620a7, re-pointed to a stub; the stub hands the set being made, the making's
  rdi, in r9 and the handler passes X4's 1 on).
- The reader (0x1165340, its entry hooked: its first instruction on a trampoline).

Both load an animation file that is not resident through the engine's own synchronous load first (GetAssetIntern's
r8b=1 branch, bounded, as shape_order's 'sync' and character_play do: the key queued with 0x21 under the lock
0x6b60ec0, the wait on the loader's semaphore *0x6b60ee8), then run X4's code, which now finds the file: a set made
in play is made loaded, a set read in play is loaded before it is read.

- The instance init (InitPartAnimations' call of 0x880d10 at 0x755145, re-pointed). An instance whose part's set is
  not loaded yet (a set made before X4's own loading, or whose file was absent) loads it through the reader, with a
  stand-in timeline holding only the set, before X4 builds the instance's animated value from it. That build reads
  the paths' lengths: the SequenceControlUnit's constructor 0x11691e0 starts the first state at the thread's time
  less a phase of the first stage's length, drawn from the owner's ID.

So on every client, whoever reads first, an instance made in play animates from a loaded set from its first tick.
Making and reconstruction start no sequence (0x1163e40 and 0x1160c80 sample the paths at local time 0); the
sequences' own times are anim_clock's.

It acts on the simulation's thread only (the frame thread, which also runs the render pass and the cache build:
those load the same way), in admitted frames, and in the snapshot's boot frames once X4's own loading is over (the
asset manager's loading flag +0x104660 clear; while it is set GetAssetIntern loads synchronously itself). Other
threads pass through (counted as foreign). 'observe' keeps the three hooks without loads.

## Rows and failures

ANIM_LOAD_ROW, in admitted frames: a set made in play (kind=c), a set's first read and the read that loaded it
(kind=e, kind=l), an instance initialised from a set that was not loaded (kind=i). Each with the tick, thread, scope
(view_points' UI scope; 7 under a cache build, 0 the simulation's own), residency before (r, a, i), whether the gate
loaded it, whether it was loaded after, the set's name (the template's, portable), the reader's owner (its portable
key) and the first eight X4 return addresses.

The arming refuses unless the reader 0x1165340 with its first instruction, the making 0x1161fe0 with its call,
InitPartAnimations and 0x880d10, GetAssetIntern, the load queue and the loader's loop match the pinned bytes. It is
installed before the snapshot load (CAS). Every gate tick checks the entry and both call sites (stop 250, why
entry_lost / init_site_lost / site_lost). A load that does not end within ANIMLD_WAIT_MS, an unreadable asset entry
or a missing loader lock stop it too (why sync_timeout, asset_entry, loader). The stop restores by CAS.

## Linux

No Linux twin: it would need these three sites in the Linux binary, the Linux engine's synchronous load (its asset
queue with the first-taken flag and the loader's semaphore, not found) and the anim_clock twin first. The play
overlay sets it false for Linux players.

## Removed (8 Dec 2026)

The module, its Lua methods, switches, tests and tools were removed with the cut of code no game reaches (group 1
of the 8 Dec cut proposal, accepted by the owner). Its stop reason number, if it had one, stays reserved. The code
is in the history before that commit.

## Restored (15 Dec 2026)

Restored on the Rust release line (0.27.0) as a C module, session default 'sync' as in 0.26.5.9 (10 Dec, a9743593b):
a continued save split for one step at step 3 in 3 of 4 replays (a docked ship's bay platform one step ahead on
one PC); with 'sync' 5 of 5 replays had no desync line. Its patches are rows of the gate's original-byte view.

## 28 Dec: a late join's admission

The same two games as in shape_order.md: 35 and 23 animated parts of the other player's sector did not stand at the third
player in step T+1 (0 in joins without another sector). The admission's makings run on X4's main thread; 'sync' loaded on
the MoveWorker alone. They count as it now; their rows say thread=a.

# World created: history

What was found, and why the code is the way it is. Newest last.
Module: `src/native/engine/determinism/creation/world_created.h` (before the move `lockstep_world_created.h`).

## 2026-10-29: portable identities for objects created after the load

The hook. XLib::IDBase<UniverseID>::AssignNewID (`0xcc220`, 268-byte body pinned, entry word swapped by
compare-and-swap, the five-byte home-store prefix relocated to thunk 448..511). Every UniverseID of the process takes
its runtime ID there: both U::Component constructors (`0x3d1da0`, `0x3d2400`), UI elements and effect creators, 96
direct callers. The wrapper runs the original once and, while recording, appends the new runtime ID and the calling
thread's class to a pending list. It reads nothing else and calls no engine function.

Assignment. At the gate boundary before the next tick is admitted (main thread; the MoveWorker has joined) the pending
list of frame T is resolved:
- Find (`0xced70`) must still find the object with `object+8 == runtime`, else the creation was transient (made and
  removed within the frame);
- the verified IsRealClass bitmap must contain Component (22); bullets (11, the bullet module's domain) and view-local
  presentation classes (cutsceneanchor 32, effectobject 42, fogvolume 46, holomap 58, lensflare 61, stardust 97,
  uielement 105) are excluded and counted;
- creations off the MoveWorker (TLS record `+0x314` view 1; not the main thread) are counted as foreign and stay
  unmapped: their interleaving with the MoveWorker is not ordered, so no ordinal may depend on it;
- key = (parent portable ID, class vtable RVA, macro name hash). The parent is a saved ID, an earlier created ID, a
  created ID assigned earlier in this pass (parents are resolved first), 0 without a parent, or 1 when the parent has
  no portable identity;
- ordinal = rank among this frame's MoveWorker creations of the same key, in resolution order (parents before
  children, otherwise creation order). MD, AI scripts, job spawns, weapons and kills all run on the MoveWorker in VBI
  slot order, so the rank is deterministic whenever the simulation is;
- ID = 1<<63 | T<<40 | 40-bit hash(T, key, ordinal, salt). A collision with a live ID takes the next salt
  (deterministic, counted).
No runtime ID, pointer, thread ID or wall time enters an ID. Modules, weapons, shields and pilots of a created ship are
keyed by the ship's created ID plus their own class, macro and ordinal. A parent cycle (not a tree) is given the orphan
parent.

The macro is read the way the registry reads it: the macro at `object+0x60`, its vtable U::Macro (`0x2ba5430`), slot
18 must be the getter `0xefb10` that returns the MSVC string at macro `+0x20` (length `+0x30`, capacity `+0x38`); the
name hash is FNV-1a with 0 meaning no macro and 1 an unreadable one.

Lifetime. Each boundary looks every live identity up again and retires the destroyed ones from the runtime<->created
table. World captures add a row for every live identity present at the capture and keep it, absent after destruction
like a saved row. Pending overflow, a full table, salt exhaustion or a tick beyond 2^23-1 stop the gate with reason 96
(fail closed; 91 is the pilot module's). The saved lookup is unchanged; `world_identity_portable` adds created IDs.
With native_gate_portable_created the ordering and keying modules use them too (`world_identity_key`); every table
change bumps the created generation.

Reads of X4 memory here go through a guarded copy: clang's `__try` covers faults only inside calls, so the copy is
reached through an opaque function pointer.

## 2026-10-29: load-created objects (native_gate_created_load)

A long run with all fixes first differed at tick 592 on AI owners keyed by the unportable marker of the script RNG:
about 20 ships (20 unmapped pathing agents every frame) with their pilots and engineers, running scripts from boot
phase 2 on. The load creates them after the snapshot import and before the seal, so they have no saved ID, and
recording only started at the seal, so they never got a created ID; their per-tick rank keys followed the native
execution order. With the option the hook also notes every AssignNewID between arming and the seal (runtime ID and
thread ID; a test snapshot makes about 1.37 million). At the seal (main thread, before frame 1) the still-present
Components without a saved ID, not excluded, of the thread that made most of them get created IDs exactly like later
creations, with tick 0: key = (parent portable ID, class, macro), ordinal = rank in that thread's creation order,
parents first. Objects of other threads stay unportable (load_foreign). Note overflow or more candidates than one
resolve pass holds assign none of them (load_skipped) rather than a partial, order-dependent set. Load notes are a
lock-free append; a slot whose writer has not finished reads runtime 0 at the seal and is skipped.

## 2026-10-30: the live table's size

A long play run had 13,108 live identities at tick 15,548, 0.34 more a tick; 131,072 entries would have lasted 3.2 h
at 30 Hz, so the table holds 524,288 (indexes at half load).

## 2026-10-30: runtime IDs share the hook

The runtime IDs module routes allocations through the same AssignNewID hook (`rid_assign`); the Linux gate has its
own hook, reads, macro and class lookups (CREATED_OWN_PLATFORM).

## 2026-11-03: stacks of load-created objects (diagnostic)

A hot joiner's load made 85 objects the session never had: seven job ships with parts and crew. With
native_gate_created_load_stacks = a runtime ID, each load note at or above it (a save's IDs are all below its next ID)
records its call stack; the seal writes them as CREATED_LOAD_STACK rows (frames as X4.exe RVAs, `@` before an address
outside it) to the crash note and the debug log, after a summary line. With the value 1 it keeps a ring of the last
65,536 notes of any class and writes only those of objects the load created: an object's class is not yet its own
when its ID is assigned, so a filter by class at note time missed them. Nothing is called or written in the game.

## 2026-11-07: a hot joiner takes the session's rows

A joiner's census takes the rows of created objects the session's capture already held (alive at the join tick): each
key's created entry is marked captured and its row appended, as a capture does for an object it finds.

## 2026-11-19: room for four times the notes

A session save of a played universe made 1.36 million notes and 365 candidates; the same save loaded with every zone
at high attention made 4.52 million notes, which overflowed the 2^21 notes of the time. The set was skipped without a
word, about 21 ships stayed without an identity, their draws came from the frame's natural word (the once-a-second
attention check `0x6d1ff0` draws its next time there), and the clients parted from tick 23. So: 2^23 notes (committed,
touched only as far as the load goes), as many candidates as one resolve pass holds, and a skipped set is a watched
counter (an ERROR DEGRADED row for load_skipped).

## 2026-11-26: capture rows already in order

Rows taken up before are sorted, and new ones come in creation order, whose created IDs only grow: a list that is
strictly ascending already is what the sort gives (the order of distinct keys is unique), so it is left as it is;
anything else is sorted from this order as before.

## 2026-12-02: one gate for both X4 builds

The entry, the pins, the map and the macro facts go through the build table.

## 2026-12-06: the sweep in batches

The per-step sweep reads every live object's ID, a cache miss each (0.55 ms of a busy step's 0.65), so it asks Find
for 16 objects at a time and prefetches their IDs: the misses overlap, and the entries are still judged one by one in
the table's order.

## 2026-12-31: a step with very many things

A players' game (0.29.7, two PCs, about 1,400 ships in one battle) stopped on every PC with reason 96, and its save again
69 to 254 steps after each load: 420,000 to 456,000 notes in one step, the list held 2^18. One call path made them
(RUNTIME_IDS_CALLER at the stop): X4's own fight scripts make a script group for every enemy a ship sees and drop it in the
same step. Nothing of them is left at the boundary, so nothing of them needs an ID; the list only has to hold them.

So a frame's list is an address range of 2^24 notes with memory for 2^18 (4 MiB, as before); when it is full it gets 4 MiB
more, inside the step, and keeps them. A step with 456,000 things costs 4 MiB once in each of the two lists. A game that
never has such a step has the memory it had. Limits that stay: 2^18 new Components that one frame KEEPS (stage kept_full;
the list of candidates; before, the note list's end came first) and 2^19 living ones in all (live_full).
Status: `most=` and `most_tick=` (the frame with the most notes), `grown=` (times a list got more memory). The log says
MANY_THINGS at 50,000 and again at each doubling, and writes the caller table with it.

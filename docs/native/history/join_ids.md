# Join IDs: history

What was found about runtime IDs at a late join, the X4 mechanism, and why the module is the way it is. The module:
`src/native/engine/session/join/join_ids.h`. Oldest first.

## Why a joiner's IDs differ (4 Nov 2026)

X4 writes runtime IDs into a save (`id="[0x107e7]"`), and the loader gives every object a new one.
`UniverseClass::Import` makes the component first: `U::Component`'s constructor takes the ID map's head through
`AssignNewID 0xcc220`. Only then does the import read the id attribute, and `0x79f720` maps the save's ID to the new
one for the save's references. The session's clients agree because they load the same snapshot, in the same order,
from the same head (the runtime IDs module). A joiner loads the join save in its own order, so every saved object
sits at another ID than on the session, and whatever is seeded, hashed or ordered by the ID at `+8` parts.

Seen in a late-join test: both sides placed a waiting job ship in the same step, each a different one. The faction
logic drew 77 times on the session and 81 on the joiner, and the job's request named its ship by its save ID on one
side and by a new ID on the other.

## How the saved slots are taken (4 Nov 2026)

From the joiner's load to its admission, shared allocations go two ways.

- The allocation a saved object's constructor makes takes that object's own slot. Two calls in the import go through
  thunk slots that read a node's id attribute (`0xccff0`, key `0x1fe`) into a pending ID of their thread: the call
  right before the class switch (`0x8e320f`, rcx the component's node, original target `0x7a9b50`) and the read of a
  connection's name (`0x8e573b`, rcx the connection's node, attribute `0xe4`). The next `AssignNewID` of the kind it
  names, from `U::Component`'s constructors (returning to `0x3d2431` or `0x3d1dd1`) or from the connection maker
  `0x997210` (returning to `0x9972f3`), takes that slot through `InsertAtSlot 0xcc500`. That needs the slot unused, of
  the ID's generation, below the session's next slot and on the shared list. Otherwise it takes the load list and
  counts as refused. The connection's get-or-make `0x3d87e0` (its call at `0x8e5764`, a third slot) and the ID import
  drop a pending ID that nothing took.
- Everything else takes the load list: block 29 of the map, the shared list's limit, so no slot a saved object needs
  and none the session hands out later.

Before the load the shared list gets every block up to the session's next slot, as the session's load and play
appended them. `EnsureFreeSlots 0xcc670` appends one block of `0x100000` slots per call when the free count is below its
threshold, so the module sets the count to zero around each call. The new slots are fresh, generation 0, as on the
session, where set mode never hands a slot out twice.

At the admission the head skips to the session's next slot over the run the load left, holes and all; that run stays
unused. Then the saved objects hold the session's IDs, every allocation from the admission on gets the session's next
one, and what only the joiner's load made sits in block 29, whose frees go back on its own list. The ID import counts
each saved object as equal (its ID is the save's) or other.

The same day the join overlays made `native_gate_join_ids` a join default: every late-join test since ran with it,
and a joiner inside a pilot window needs it, because the UI replay and the slots' runtimes are keyed by runtime ID.

## Replay for objects rebuilt after the admission (4 Nov 2026)

Objects the join save leaves out (the slots' virtual players) are rebuilt on a joiner after its admission with the
session's IDs, which are holes below the head there. `join_ids_replay(ids, n)` arms the calling thread's next n shared
allocations to take those slots in order, through a private list swapped in for the call, so `AssignNewID` pops them
natively. A hole below the head is on no list in set mode and its links are stale, so the replay writes its own links.
`join_ids_replay_end()` returns 1 only if exactly n were placed, each the one it names, with no other shared
allocation of that thread in between.

The native `AssignNewID` returns no ID in rax; it only stores it at `+8`. The first replay compared the return value
and counted two wrong IDs in a test run from that alone, so the replay reads the ID at `+8`.

## The reference watch in the load (5 Nov 2026)

A placed object is reported to the join's reference watch (`join_rw_load_hit`), so the watch can follow it during
the load.

## Attention states at the admission (9 Nov 2026)

The admission's attention fixes call X4's `SetAttention`, which allocates (animation units, sequence control units).
Those allocations take the joiner's load list while `join_ids_admit_load` is set, so the session's next ID, already
set by the skip, stays where it is.

## Saved MD cues (9 Nov 2026)

A mission's ID is its cue's. The cue import constructor `0x11121d0` (this, ?, node) makes the handler first
(`0x111224e` calls `0xcaab00`, whose `AssignNewID` returns to `0xcaab18`) and reads the id later (`0x1112ed4`:
`0x125360(node, 0x1fe, 0)`). So on a joiner every loaded cue took the load list. In a test join a mission had one ID on
the session and another on the joiner, and whatever names a cue by ID missed: the UI replay's mission and offer
references, accept arguments, and the ownership table.

With `native_gate_join_cue_ids`, for that caller while the load list is active: the import's frame is found by
unwinding (return address `0x1112253`), its node is r15 (r8 from the entry on; the first 131 bytes of the function are
pinned), the id is read by the engine's own integer reader, and the cue goes into that slot through the same
placement as other saved objects. Cues the load itself instantiates (`Cue_CreateInstance`) keep the load list.

A cue's id in the save is the save's own ordinal, not its runtime ID. The first build placed cues at the ordinals and
broke the join; it was a join default for a few hours and was taken out the same day. The package's CUEI section now
maps each ordinal to the cue's live runtime ID on the saver (session/join/join.h), and the placement takes that. In a
test join with a mission accepted before the join: digest equal at the handover, the joiner's active mission had the
session's ID, an accept after the handover applied on both sides, no desync. It went back into the join defaults that
evening.

## One gate for both X4 builds (2 Dec 2026)

The X4 hotfix build moved the code. The sites, entries and pins go through the build table, and the three
`AssignNewID` call checks compare rel32 targets.

## The rebuilt players' IDs behind the first freed slots (25 Dec 2026)

A game's second join, at step 13,489, was refused by the joiner (`rebuild_ids_arm`): the earlier joiner's player could
not be given its IDs. The replay asked that a slot be below the shared list's head, which was true as long as the list
only counted up. With recycling freed slots come back to the FRONT of the list, first about 3,800 steps into a game: from
then on the head is any slot. In that package the head was a used-again slot below the player's, whose IDs were in use by
nobody, not in the list and not waiting. A third player's join and a Resync's joiner are the same case.

With recycling the replay now asks the session's own list, which the joiner has taken over by then (`rrc_join_import`):
the slot is within the package's blocks, unused here, and neither in that list nor among the freed ones that wait. It
gets the ID's generation, for the load has not placed it. Without recycling everything is as before. A refusal names the
first ID and why (`rebuild_ids_arm:slot2:n3:id1f920a:why1`; the numbers are in join_ids/c_kept_place.h).
NOT PLAYED when written.

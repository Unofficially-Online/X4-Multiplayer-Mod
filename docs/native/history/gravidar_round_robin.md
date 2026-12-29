# Gravidar round-robin (ai_schedule): history

What was found, and why the code is the way it is. The module: `src/native/engine/determinism/scripts/radar/gravidar_round_robin.h`.
The name is historical: the module fixes the Gravidar's sector round-robin, not an AI scheduler. Newest last.

## 2026-10-28: why

In census runs hundreds of AI owners ran the same script sequence with identical draws one gated tick apart. The
script schedulers are not the cause: AIDirector::Move (`0x106d250`) runs the contexts of its double-buffered wake
vectors (director `+0x200` / `+0x218`) and moves timed wakes (multimap director `+0x1c0`) whose time is <= the
simulation thread's game time; MDScheduler_Update (`0x1121f80`) pops its heap while time <= that time. Neither reads
a wall clock, caps work per frame or keeps a cursor. What moved was their input: the shifted chains start with
event_gravidar_has_scanned interrupts (move.seekenemies, order.fight.escort, fight.attack.object.*).
ActiveGravidarUnit slot 7 (`0x10acd70`) posts that event while the Gravidar thread scans a sector (`0x10b34c0` ->
`0x10b5410`), into the worker's private command list `+0x69b0`; the next publish (`0x10b12c0`) splices it into the
event queue.

## The round-robin in X4

Gravidar::Run (`0x10ae0e0`) scans the player's entry (`+0x68d0`) every pass, but the other entries of its sector
list (`+0x68b8`, 32 bytes, the sector first) are visited round-robin: max(1, count/10) consecutive entries per pass
from a cursor in a stack local of the thread loop (`rbp-0x70`: zeroed once at thread start `0x10ae18e`, read
`0x10aeffa`, stored `0x10af119`, wrapped at count; the arithmetic is `0x10aefd0..0x10af119`). Gravidar Init
(`0x10aff30`, from GameClass::Load) builds the list by binary insertion on the sector object's ADDRESS
(`0x10b0260..0x10b030b`) and then starts a load pass at once (`0x10b0fed`). Two clients loading the same save
therefore scanned different sector windows whenever their allocators placed the sectors in a different address
order: one client had six late sectors among its first fifteen entries, so its load pass and every later window
differed (Gravidar units per pass 1341/536/983 against 1048/986/725). The cursor itself was 0 on both clients
(boot_writes=0).

## The fix, by mask

- 1 cursor: zero the idle cursor before the load pass (phases 1-2, or phase 0 while the Gravidar is disabled), check
  it at admission, and require the native advance before every gated publish, hashed with tick and count.
- 2 hold: while the Gravidar is still disabled (`+0x44` == 0, so no publish or reset can wait on it) in phases 1-2,
  mark the idle worker busy (ready byte `+0x6988` = 0) under its ready lock `+0x6960`. Init then skips its kick, so
  the loaded world's first pass is the one the first gated frame starts, with the synced game time and a fully
  loaded world. The byte is set back to 1 at phase-3 entry (and at the stop); admission then requires cursor 0.
- 4 order: the gated publish runs with the ready lock held (recursive), so the pass it kicks waits at its own lock
  barrier (`0x10ae24c`) while the entries are permuted, under the list lock `+0x6890`, into saved-sector-ID order
  and the player's index (`+0x68d0`) is remapped. The pass reaches entries only through that vector (its base is
  read only by Run and the sector scan `0x10b34c0`; no entry address or index is kept). After the pass, before
  anything else can use the vector, the address order and index are restored, so the publish keeps its own
  consistent layout (`+0x68e0` index map, unit index lists). Windows are then identical on every client.

Failures stop the gate with reason 84.

## 2026-10-28: sectors without a saved ID

In one save the list had 153 entries for 152 imported sectors. An entry whose sector has no saved ID gets a fallback
key from its macro name (`+0x60`; U::Macro (vtable `0x2ba5430`), name getter slot 18 `0xefb10` returns `+0x20`, an
MSVC string) mixed with its parent's saved ID (or the parent's macro); fallback keys carry bit 63 and sort after
saved IDs. Only an entry without any portable key, or two equal keys, refuses.

## Finding the cursor

The cursor slot is found once per bind by its frame: the thread trampoline (`0x14b7740`) calls Runnable slot 1
(Run), so [E] is its return address (`0x14b779a`) and [E+8] Run's home of `this` (written at entry, only read
later); the slot is E - `0x288` (8 pushes, rbp = rsp - `0x1d8`, rbp - `0x70`). The frame is re-checked before every
access. Only an idle worker is touched. No code byte is patched; the stop restores the ready byte and the address
order.

Pins: Run (frame layout, cursor init, read and store, ready barrier, round-robin, player index), the trampoline's
slot-1 call, the scan's list bound, Init's address-ordered insertion and its enable-and-kick tail (no kick while the
ready byte is 0), and the publish (ready lock, ready test, kick).

## 2026-10-30: the Linux gate

The Linux gate includes this file with its own platform facts and thread access (`AI_SCHED_OWN_PLATFORM`).

## 2026-12-06: the radar turn

gravidar_turn's divisor enters the cursor model here (`ai_sched_divisor`, `ai_sched_turn`).

## 2026-12-27: a sector the session's radar never heard of

MEASURED in la-0296-three-m13 (three players, the third joined at 18,525): out of step after 12 steps. The joiner refused
the session's place in the round, `gravs side=joiner why=cursor value=36 count=153 joiner_count=154`, and began at 0, so
its ships' radars looked at other steps than everybody else's; the first script that ended elsewhere was a
move.seekenemies, two steps behind the join.

The sector too many is `cluster_black_sector01`. A stock script (cpu_ship_manager) makes this empty cluster in the running
game, here between steps 2,480 and 2,540, with `create_presentation_cluster persistent="true"`. X4 fills the Gravidar's
list in Init alone, at a load; a publish only reads its bounds. The session, which had begun as a new game, went round 153
sectors to its end; a client that loads the save goes round 154. A Resync loads on every client, and all have it.

The package now carries the round itself: behind the cursor one GRAVS record of the kind LISTED for each sector, its order
key, in the order of the pass. At the admission `ai_sched_leave_out` compares: what the joiner's list has beside the
session's sectors is left out. The entries stay in X4's list, which its index map needs; the plan puts them behind all
others and for the pass the list ends before them. After the pass the end comes back together with the address order.
Count, cursor and order hash are those of the session. `left_out=` in the status row says how many, `left_passes=` how
many passes ran without them.

NOT COVERED: the session has a sector which the joiner's load lacks. Then nothing is left out and the place is refused as
before, with the same row. READING, not seen: two such clusters of one macro in one save have one key, and a plan with
two equal keys stops the gate; left-out entries are free of that check, a load of everybody is not.

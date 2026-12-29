# World nav: history

What the census reads of a ship's navigation state, and why it reads it this way. The module:
`src/native/engine/session/world_nav.h`. Oldest first.

## The enriched navigation fields (28 Oct 2026)

Added with the census schema `WORLD_IMPORTED_2`, which hashes a ship's navigation timing and its owned pending state.
In X4 9.00 the two 16-byte pending entries are the agent's `+0xed0` and `+0xee0`, not storage the controller owns.
`0xea2a20` selects an entry through controller `+0x50`; `0xea35e0` resolves its leading runtime ID and may post events;
`0xe8f250` maintains the second word. The capture calls none of X4's getters: it only reads memory.

The links are checked before anything is read: the object's controller at `+0x200` with the NavigationController
vtable, the controller's owner, and the agent's banks (`+0xad0`), parameters (`+0xe10`), commands (`+0x6e0`) and
pending entries (`+0xed0`) at their fixed places after the agent, and the agent's owner back at the object. The two
global pathing-state buffer indices (read and write) must be 0 and 1 in some order.

A runtime ID in a pending entry or a bank is hashed as its portable ID; one that has none makes the capture fail
(`nav_pending_reference_unknown`), so a census never hashes a process-local number.

## Two reads, not a lock

The snapshot is taken twice, each time between two link reads, and kept only when both are equal. That detects a
change seen during the read. It does not hold X4's own lifetime lock and cannot rule out a change and change back
between the reads.

## The packed layout

Only named fields are packed, never struct padding, as little-endian bytes in a versioned layout: 79 timing bytes,
190 motion bytes and 99 raw bytes. The older schema is packed elsewhere.

## Shared with the Linux gate (2 Dec 2026)

When one gate served both X4 builds, the Linux gate (`linux/gate_world.h`) kept its own reads but took the
snapshot type, the reference resolution and the packing from here, so both gates hash the same bytes.

## The stamp of a ship nobody has anything to tell (27 Dec 2026)

A late guest was sent away at the join's first step for one ship of 730,000 (test game shield4-0296lj2-late2, step
3,159). Every part of that ship was alike but its timing sum, and the sum could be calculated back: the host's controller
was never asked (time -1, no bank), the guest's was asked in that very step. The question comes from a look at the ship
from one PC's own view, and its only trace is the stamp: the refresh reads it to do its work once per time and bank.

What that work is stands in `path_stamp.md`: a pending entry, a waypoint time over -0.9999, an arrival not yet told. The
timing preimage leaves the stamp out (12 zero bytes) when neither bank has any of the three; whatever could still be told
once or twice keeps it. The raw preimage keeps it always. A desync by a double or a lost event shows as before, in the
pending entries, the waypoint times and the arrival bytes themselves.

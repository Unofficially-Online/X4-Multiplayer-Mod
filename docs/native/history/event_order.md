# Event order: history

What was found, and why the code is the way it is. The module: `src/native/engine/determinism/scripts/event_order.h`.
Newest last.

## 2026-10-28: what X4 does

The schedule `g_EventSourceSchedule` (`0x2f6a9c0`) is a unique red-black set of (earliest pending time, EventSource
pointer) nodes (`+0x20` double, `+0x28` source; header and end `0x2f6a9c0`, root `+8`, free list `+0x10`, begin
`+0x20`, size `+0x28`). Its insert (`0xa6e6f0`), its erase-by-key (`0xa46f90`) and the three inline copies in
ProcessDueEvents (`0x99bb50`; erase `0x99c0b0` and `0x99c1a4`, insert `0x99c2b4`) all compare time with comisd and
break ties on the unsigned source address. Per-source events live in a time multimap at source `+0x20` (FIFO on
equal times).

ProcessDueEvents walks the set from begin, copies every due event of each visited source into a static batch
(`0x39943e0`, `0x38`-byte slots: `+0x18` source, `+0x28` event, `+0x30` time; its count at `0x38f4bc8`, capacity
`0x10000`), repairs the set, then delivers the batch in slot order through DeliverEvent (`0x99c470`). Equal-time
sources are therefore delivered in heap-address order.

## 2026-10-28: the fix

The set and its comparator are never changed: only the delivery call at `0x99c3d1` is redirected (its rel32, inside
one aligned qword compare-and-swap, instruction boundaries unchanged) through THUNK_JUMP 1984. The first call of a
pass reorders the undelivered rest of the batch by source run on (first time, saved ID, else runtime ID after all
saved ones, address, native slot); events inside a run keep native order. Each entry is still delivered exactly
once, from the slot the native loop is about to release. Sources without a saved identity are ordered by runtime ID
and counted as local: their order is portable only if runtime IDs are.

Census rows (native_gate_event_rows): one per collected batch entry, written when its pass is ordered, during boot
passes and gated ticks up to the limit. Same population as entries=; slots a dying source clears later are kept.
They feed a two-client event diff.

Pins: ProcessDueEvents around the rel32, DeliverEvent, the slot release (`0x99ba70`) and the EventSource
destructor's batch scan (`0x998f83`, which clears only `+0x18` of its slots).

## 2026-10-29: created identities

With native_gate_portable_created a source with a created identity is class 'created' and ranks after every saved
source and before every local one, by created ID (`determinism/creation/world_identity.h`). Saved and local runs
keep their class values, so their order and the order hash are unchanged when it is off.

## 2026-10-29: view-local sources

U::UIElement components (vtable `0x2b6cc38`; class 105, which the created identities also exclude) are made and
killed by each client's UI (the HUD target elements, UIElementList), so their events differ per client by design. In
a camera test one client's camera, anchored elsewhere, killed six of them at once at tick 15, the other client one by
one at ticks 22, 23 and 37. Their runs are still delivered in place, but they are left out of the order hash and of
local=, ties= and local_ties= (ties are taken between the remaining runs) and counted as view_runs= and view_entries=
instead.

## 2026-10-29: the delivery RNG scope

The delivery goes through `event_rng.h`: due-event listeners draw from (tick, source key, event type, due) when
native_gate_event_rng is on.

## 2026-10-30: the Linux gate

The Linux gate includes this module with its own addresses and patch (`EVENT_ORDER_OWN_PLATFORM`) and reads X4
memory through its guarded copy instead of `__try`.

## 2026-11-05: rows from a start tick

native_gate_event_rows_from starts the rows' window at a tick (a hot joiner's window starts at its join tick).

## 2026-11-15: the scopes of slot players

A due event whose source is a slot's own player is delivered inside that slot's scope (`pilot_death.h` sets the
hooks); scripts nobody owns hear the events of every player.

## 2026-12-02: both X4 builds

Addresses map to the hotfix build through the build table.

## 2026-12-05: catch-up before delivery

`anim_clock.h` catches a bay's and a production module's animation units up before a due event of their owner is
delivered, outside every scope.

## 2026-12-24: the look at the next events

Most due events are an object's that nobody has touched for seconds, and X4's delivery waits for the memory. Each delivery
asks for one link more of the next five events' objects (`perf/v3_events/ahead.rs`; nothing is written, no result can change).
It was written into the Rust half of this module alone, and the library links the C half: in every game its counter stood at
0, and a pair of games that seemed to measure it measured nothing. `event_order_ahead` is the call in the C half, set when the
delivery is patched; the C test holds the places it is handed. X4MP_V3_EVENTS_AHEAD=1 turns it on, off until a pair of games
shows what it brings; `v3ev_ahead` must then be above 0.

## 2026-12-31: a run is one source's events of one time (X4MP_EVENT_TIMES)

Two PCs, one with its cockpit radar off: the three pieces of loot of a wreck had the shared numbers N, N+1, N+2 on one
and N+2, N+3, N+4 on the other, seen 12,700 steps later when they vanished by age (NUMBER_STORE dead_ids unlike once,
the world's sums alike to the end). In the step that made them both PCs gave the same numbers to the same takers in
another order (RUNTIME_IDS_ROW sum alike, seq unlike). The event rows of that step: X4 had posted three
U::MappedBoundsChangedEvent (`0x2ba5990`, from the player's radar, AI::Gravidar `0x10b34c0`) for a sector on one PC
only, due before the sector's TradeCompletedEvent (`0x2baaaf0`), and a run took the time of its source's first event: the
trade and the two cues that hear it came before the loot there, behind it on the other PC. Eight of the first 46 steps
handed the shared events out in another order that way.

Now a source's events of another time are a run of their own. An event only one PC has can no longer move a shared one:
it is a run of its own, or stands beside shared ones of the same source and time, which keep their FIFO order. Events of
one source stay in time order, as X4 keeps them; between them stand those of other sources that fell due in between.
split= counts the runs begun for a change of time (each PC's own number). X4MP_EVENT_TIMES=0, the host's, is the old
order.

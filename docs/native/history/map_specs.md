# Map specs: history

What was found, and why the code is the way it is. The module: `src/native/engine/presentation/ui/map_specs.h`. Newest last.

## 30 Nov: one client's map moved its simulation

Three runs of three parted on slot 2, first at tick 6,026. Client 2's map looked at a far sector (about 250 km away)
at tick 6,015. At tick 6,024 a Gravidar scan on client 2 had a player-owned ship at a position several kilometres
from where client 1 had it: the same scan, the same units, the same sector schedule, ranges, factors and visibilities
on both clients (diagnostic rows). The ships around it differed the same way: one was 47 km away on client 1, outside
the pair bound (range 40 km x factor 1 x (visibility 0 + 1) + both sizes), and 15 km away on client 2. On client 2 the
player's ship saw 41 of them. The scan put them into the player's live view (ObjectEnteredLiveView at 6,025, which
makes them known to the player), the fighters among them saw the player's ship and attacked it on client 2 alone, and
the clients parted at 6,026. The census (the simulation's own transforms) was equal: only the published poses
differed.

## What X4 does (9.00, static reading and the rows above)

- The Gravidar's sector scan 0x10b34c0 takes every unit's pose from the published view caches (0x3dde10 through the
  cached parents).
- A component's cache is published by U::Component::BuildCache 0x3d4a80, in the simulation frame on every client,
  when a cache specification of it or of an ancestor is due. The list is at +0xd8 (0x20-byte entries: kind, flags,
  truncation class, interval, last time). AddCacheSpecification 0x3d5180(component, kind, &flags, truncation class,
  interval) adds one, and the count goes up the parent chain (+0x1e8).
- The simulation adds its own: a sector's kind 2 at an attention change (Sector::vfunc701 0x78d870); zones, gates and
  highways; the load's one-shot kind 7.
- The map's behaviours add kind 8 for what they show: RadarBehavior and UniverseMapBehavior slot 144 0xdc3a00 ->
  0xdcaa90 (flags 9 on the zone of a shown object, flags 2 on its sector) and slot 11 -> 0xdc8dd0 (flags 9), with
  interval -1, from the client's frame.

So what a client's map shows decided which poses its simulation read, and a look at a far place republished poses
there on that client alone.

Measured over ticks 6,014..6,030: the simulation's own calls (kind 7, the one-shot of a new component or a zone
change) ran outside any client-local scope, alike on both clients. The map's kind 8 calls came from GameRender::Move
(0x121c225 -> 0x983382 -> 0xe19901 -> 0xdbc8c7 -> 0xdc8d62 / 0xdcaaf7): in render scope on client 1 and in player 2's
presentation scope on client 2, two or three a tick, on other zones on each client. The only other client-local call
was a kind 7 of a UI-made local component (UI slot 6).

Corrected 6 Dec (static): the sector's own request is 0xdc8d5d and a highway's 0xdc99da, both flags 9. 0xdcaa90's
parent of class 0x28 is a docking bay: its two requests are for a docked ship.

## The fix

AddCacheSpecification's entry jumps to this module; its first instruction (`mov [rsp+0x20],r9d`) runs from a
trampoline on a private near page, which then continues at 0x3d5185. A kind 8 call on the frame thread inside a
client-local scope (view_ui_scope: the presentation scope, the client's own view calls, the dispatch of presentation
ids, render slot 10, UI slot 6, a camera event) does not add the specification, so the component's list and counts
stay as the simulation keeps them on every client. Every other call is X4's; a call of another kind passes at once
(about 60 a tick are the simulation's).

The cost: the map shows a far object at the pose the simulation last published for it (a sector's own
specifications publish it while the sector has attention), not refreshed for the map alone. map_fresh gives the
refresh back on every client alike: the sectors and highways refused here are noted for it (mspec_note). 'observe'
counts the same calls and lets them through.

Fail closed: the entry is pinned (its 0x2be bytes) and checked at every arm; the hook is checked every gate tick (lost:
stop reason 255) and restored at the stop.

## 30 Dec 2026: one more build on one PC (X4MP_REQUEST_LIVES)

In nine of nine games in which player 1 left a fight's sector every 100 steps, a ship nobody was near any more stood
elsewhere in the radar's copy on one PC, by up to 10 m, from the row of 380 on; once a wreck by 6 m. Test rows that name
the requests (X4MP_PLACE_ROWS) showed why: behind a player's leave his PC alone asks a zone for its parts (kind 7, flags
4), because an effect of its own picture goes. X4 merges a request into the entry of the same kind and begins its time
anew (0x3d5180), so between the two builds of a request for places (flags 0x19) the ships below got a third place.

Now `lives.rs` remembers such a merge with its own flags; behind the next build the entry keeps these alone. Each request
is built twice, as without the other one. The part's list goes into both copies as before.

# Ship bodies: history

What was found, and why the code is the way it is. Module: `src/native/engine/determinism/attention/ship_bodies.h`
(before the move `lockstep_ship_bodies.h`). Newest last.

## 2026-12-01: players 2..N far from player 1 keep their ships' bodies

Reported in the Terran Cadet start: players could not travel through an accelerator. Measured with the same script
as player 1 and as player 2 (the ship put 5 km in front of Mars' accelerator FMK-315 to the Moon, throttle up, nothing
else): X4's own player passes the ring and jumps at tick 1427 (the accelerator's trigger contact, its gate pass, the
jump); player 2's ship flies through the ring at the same place and speed and comes out of the far side in Mars. Its
ship had no physics body at all: the physics trace had no body of that ship in any scene from its arrival, and in memory
it had attention 9 with Destructible `+0x260` / `+0x268` empty. So no contact with the trigger was ever made: no
collision event, no gate pass. The same ship in travel mode through the other accelerator RBA-509 jumped, and so did
every autopilot leg (the autopilot's path posts the transition itself).

Why (read in the 9.00 image): whether a ship wants a body is Ship slot 876 `0x7d7f60`. Destructible slot 701 asks it at
every level change, and Ship slot 674 `0x7cc810` asks it every frame while the ship is at attention 9 (create `0x1c40`
when wanted and missing, release `0x1c48` when present and unwanted). Past its other tests (an active level, the
zone's physics scene from Zone slot 943) it takes two distances, both with U::Component::GetTransformRelativeTo
`0x3db8a0` at the thread's game time, and both against 250 km (the squared length in single precision against 6.25e10,
the constant at `0x2cbef20`):
1. the ship from the scene's anchor zone (scene `+0x40`): within 250 km, a body;
2. when X4's player object is not in that anchor zone (`0x7d81c0`: cmp rbx, rdi; je false), X4's player from the ship:
   within 250 km, a body (`0x7d82fb`: ja false); otherwise none.

Stock X4 anchors scene A at its player's zone, so its player's ship and everything around it pass test 1 or 2. A player
2..N shares its sector's scene with the first view point in it (view_scenes). In the Terran Cadet start both players
begin in Mars (scene A anchored at player 1's zone), and Mars' accelerator to the Moon is 271 km from that anchor:
player 2's ship there failed both tests and lost its bodies; RBA-509 is 205 km away, so there it still had them. Any
player 2..N more than 250 km from the first view point of its sector had no collisions, no gate or accelerator trigger,
and the ships around it none either.

The fix, on every client alike (simulation): the two "too far" exits of Ship slot 876 go through stubs on this module's
page to one rule, X4's second test for every player. When a latched view point other than view point 1 (X4's own
player's, which X4 has just asked about) is the ship itself or is within 250 km of it, the ship wants a body, as it
would near X4's player; else X4's answer stands. The distance is X4's own: its call `0x3db8a0` at the calling thread's
game time (TLS `+0x300`), from a PosRot started as slot 876 starts its own (translation 0 and the rotation rows at
`0x23127c0`), and X4's sum `x*x + (y*y + z*z)` in single precision against X4's constant. The view points are latched in
the simulation's order, the same list on every client, so every client answers alike. With player 1 alone, or every
player within 250 km of the anchor, nothing changes.

The stubs: stub 1 (`0x7d81c0`) repeats `cmp rbx, rdi`; `jne` goes to X4's second test (`0x7d81c9`), else the question.
Stub 2 (`0x7d82fb`, the comiss's flags) is `ja` to the question, else a jump to "yes" (`0x7d8301`, `mov al, 1`). The
question calls the rule with the ship (rsi) and jumps to "no" (`0x7d8081`, `xor al, al`) or "yes". The stack is
16-aligned at both sites (three pushes and `sub rsp, 0x80` in the prologue, nothing pushed after it). Original bytes:
`48 3b df 0f 84 b8 fe ff ff` and `0f 87 80 fd ff ff`; each site becomes `jmp rel32` to its stub plus a nop.

Pins (they refuse the arming): Ship slot 876 whole (`0x3a8` bytes, the sites as X4's), the head of `0x3db8a0` (`0x40`
bytes), the 250 km constant (4 bytes), and the PosRot template (`0x30` bytes). Installed before the snapshot load (no
view point is latched then, so X4's answers stand); every gate tick checks the sites (stop 228, why=site_lost); the stop
puts them back. No twin in the Linux gate: a mixed Windows and Linux session turns it off.

## 2026-12-02: one gate for both X4 builds

The pins and sites are mapped to the hotfix build through the build table like every other pin.

## 26 Dec: X4's second test is not asked while the PCs share the sectors (perf/sector_owner, the rule `near`)
Read in the 9.00 image: slot 876's second test calls `0x3db8a0` twice into one PosRot, the ship from X4's player's zone
(`0x7d8262`) and then X4's player from that zone (`0x7d82d1`), and does not empty it between the two. So the second place is
put on top of the first, turned, and with a player who is not turned the test says "within 250 km" of any ship, however far.
X4 itself never gets there: its anchor zone is its player's zone. We do, for the sectors of players 2..N. On every client
alike that costs bodies far away and nothing else. While sectors are shared view point 1 is each PC's own player, so the
test before it goes one way on player 1's PC and the other way on the others: n4-on-03, step 2,121, two ships on a super
highway had bodies on PCs 2, 3 and 4 and none on PC 1. With the rule `near`, stub 1's `jne` now goes to the question
(distance 0), the question asks every latched view point, view point 1 as well, and for a ship on a super highway only
those who fly on that highway. Without shared sectors nothing is another byte. Rust only; the C twin has no shared sectors.

## 28 Dec: only players in the ship's own sector count while the PCs share the sectors
The question goes through this PC's latched view points: its own player, and the others whose view counts on every PC. A
player alone in a sector of their own is among them on their own PC only. X4 measures across the sectors of one cluster, so a
ship in the next sector, within 250 km of that player and of nobody else, would get a body on that one PC (READING, no game
seen with it). Such a body meets nobody: a scene belongs to a sector, and that player is in another one. So with the rule
`near` a view point counts for the ships of its own sector (or of its own super highway) alone. The first test is alike on
all PCs as it is: a sector's scene is anchored at the first player there in the order of the slots. Counter:
`sown_hy_beyond` (perf/sector_owner/rides). The bodies themselves are asked for by all PCs in the same step since
perf/sector_owner/bodied.

# Path determinism: history

The module: `determinism/navigation/path_determinism.h` (before the move `lockstep_path_determinism.h`). Newest
last.

## 2026-10-28: the navigation stamp was the thread's
In a census, every timing-only divergence was the NavigationController's refresh stamp (`+0xc0` game time, `+0xc8`
pathing bank). RefreshFromPathingState is its only writer: on the first Move or transform query (GetTransformImpl)
after a bank flip, it stores the CALLING thread's TLS game time and the read bank, then posts transition and waypoint
events. Low-attention ships are never moved, so they are stamped only when MoveWorker code happens to query them; the
census showed whole zones stamped at unrelated frames on the two clients.

Bit 1: after the serial pathing join, stamp every batched agent's controller once per step, in runtime-ID order,
at the step's own game time; later queries find the stamp current and change nothing. The MoveWorker's TLS time words
are bracketed around X4's own SyncThreadGameTime and restored before X4's frame goes on.
Bit 2: lift the 1 ms QPC budget (manager `+0x218`) so UpdateBatch never switches agents to cheap mode or rotates a
batch cursor on wall-clock time. Both are restored at the stop; failures stop the gate.

The same day: the order became the portable saved ID (runtime IDs are process-local); only portable keys are hashed;
the stamp is hashed relative to the live bank (the physical phase may differ between clients, and X4 treats the two
banks alike).

## 2026-10-29 .. 2026-10-30
Order key (class, key): class 0 saved ID, class 2 the flagged runtime key `1<<63 | runtime` of an object without a
portable identity (process-local; the class taken from the key's top bit, so (class, key) is exactly the former key
order). With `native_gate_portable_created` a created object is class 1 with its created ID: saved agents keep their
order, created ones follow them in created-ID order, unportable ones come last; the hashes cover classes 0 and 1. The
walks are cached: a per-member memory of the previous walk serves as the saved-ID cache and as proof that the sorted
list is unchanged (a cached ID is reused only for the same Agent, object, runtime ID and identity-table generation).
The Linux gate (now frozen) shares the walk, the order, the stamping and the budget.

## 2026-11-25: players' controllers
A player's controller (U::PlayerController, a NavigationController: slot 1's, and slot k's under its private vtable
copy) is stamped by the same walk, in the same order. Until then only exact NavigationControllers were, and a
PlayerController's stamp stayed lazy: its transform readers refresh it through GetTransformImpl whenever their inlined
Agent test passes, on whatever asks. In a release check with the refresh watch on player 1's ship, client 2's HUD
read that ship in player 2's presentation scope (whose bank held player 2's autopilot flag) and refreshed player 1's
controller every tick until player 2's autopilot ended; on client 1 only player 1's own upkeep did, twice. At the
stand-up X4 builds the ship's NavigationController from it (the Controllable release calls the transfer constructor,
which copies `+0xc0..+0xd8`), so each client's new controller took its own stale stamp and cursor. A stamp older than
the step is refreshed by its first reader: on client 2 the step's component update took it before the bank swap, as
the walk would; on client 1 the cursor already held that bank, and the physics of client 1's own view took it after
the swap, then every step: the walk found it current and left it. The census' timing root parted at the next capture
for good. (The controller's `+0x58` word that differed is a bool and seven bytes of padding: not state.) Walked, a
player's stamp is the step's own on every client, every later reader in that step finds it current, and the stand-up
hands the same stamp on everywhere.

## 2026-11-29: cheaper, the same order
The refresh's own reads (the bank's state buffer and transition entry) are prefetched two stages ahead; the order is
rebuilt by an LSD radix sort instead of qsort (the same total order; 10,200 items in 0.85 ms on a battle profile).

## 2026-12-04: the hotfix's players
With the Steam hotfix, player 1's autopilot to a satellite ended one step apart on clients 1 and 2/3 (a desync).
The admission took the PlayerController's vtable as the NavigationController's plus the 9.00 distance; the hotfix
moves the two by -504 and -4568, so on the hotfix no player's controller was ever admitted (`skipped=` grew by one per
seated player per tick on every hotfix run; every 9.00 run had `skipped=0`). The players were in their batches all
along, skipped, and their lazy order differed: on client 1 its own view's zone update read the same bank as the walk
(before the swap), on clients 2 and 3 the first reader was the player's update after the swap, which reads the next
pass's bank, so they took each pass's waypoint one step earlier. Now each vtable maps through the build table on its
own. Counted: `players=` (the last walk's admitted PlayerControllers, and the sum).

## 2026-12-04: the walk's own stamp (native_gate_nav_walk_stamp)
A controller the walk finds already current (a reader refreshed it between the bank flip and the walk, at its own
thread's time) gets the walk's stamp, the step's own game time, as if the walk had refreshed it. A user's 60 Hz game
with two players far apart parted at the census of 12600 on one ship's timing root only: the stamp, one step apart on
the two clients, everything else equal. The walk's counts were equal at 12440; at 12500 client 1 had found 4
controllers more already current than client 2, and the stamp hashes parted (13 by 12560). A journal replay of that
game (client 1, the real game's inputs) refreshed the ship every tick and gave client 2's value at 12600: something on
client 1 alone refreshed batched controllers before the walk at another time. The store counts of three runs named no
other thread: the reader is client 1's own MoveWorker in a phase the local hold does not cover. Whoever the reader is,
the stamp it left is replaced here; the cursor it set is the walk's (current means cursor = the read bank), the pose
it copied is the same bank's. Counted: `restamped=`. Unbatched controllers are not walked; their lazy refresh stays
the reader's. A test switch (`native_gate_nav_early_read`) makes client 1 an early reader on purpose.

## 2026-12-05: cheaper with equal results (native_gate_path_det_fast)
A member the saved table did not know after its seal is asked only for its created key in a new generation (the
saved table never changes after the seal); the travel snapshot's walk shares this. The walk's refreshes call X4's
original through the local hold's trampoline when its hook would run it unchanged. Check mode (2) compares every
created-only answer with the full lookup and keeps the refreshes through the hook. The walk's hashes are taken one
64-bit word at a time (FNV-1a's step over words, a twentieth of the multiplies, 0.08 ms a step); the values differ from
the byte-wise ones, so the status says `hash_v=2` (the Linux gate keeps the byte-wise hash).

## 2026-12-26: ships that ride a highway as traffic
In games with shared sectors a small ship left a highway one step apart on the two clients, always one that was on the
highway before the player came (hl01-loop at 5,614, hl99-loop at 3,554). While a player rides a highway X4 puts a
HighwayShipController in front of the controller of every ship on it (0x5f0320; the ship's own stays at `+0x80` and
goes on following the path). The walk took it for another class and left the ship out (`skipped=`: steps times ships in
a scene). X4's own refresh asks for a later time and another bank, so a ship left to its readers has two steady
states: refreshed behind the swap by whoever draws it, or in its Move before the swap, one pass later. Which one is
settled when the ride begins, by the stamp the ship has then, and a ship asleep in X4MP_V3_REGISTER has an old one. As
long as every client has the same ships asleep, all choose alike; with shared sectors they do not. Now the walk, the
pass's own list (`pipe_far`) and the register's wake take the controller behind the highway's. Counted: `riders=` (the
last walk's, and the sum; must be equal on all clients and not 0 where players ride). `skipped=` stays near 0.

## 2026-12-06: path_stamp does the walk beside the waits (see path_stamp.md).

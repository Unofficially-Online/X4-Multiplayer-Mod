# Body pose: history

What was found, and why the code is the way it is. The module: `src/native/engine/determinism/physics/body_pose.h`. Newest last.

## 1 Nov: a wreck's new bodies

In a two-client tour, client 2's slot ship died (a U::LinearDecelerationController wreck) and had no physics body from
the next tick (attention 2). Twenty-seven ticks later attention 7 made its two bodies (records `+0x260`, `+0x268`), and
of the 683 bodies new in that step only these two had PHYSICS_BODY 'pre' states that differed between the clients, in
position and rotation. A bullet's impulse that step (`0xd528f0` -> AddImpulse `0x51b050` -> `0xbf230` -> LDC slot 22)
turned that into different angular velocities. Each body sat on the LDC's closed form at a stale game time, not at
the frame's: client 1 at start + 1 tick, client 2 at start + 3 ticks (rotations 1.7336 and 5.1668 degrees from the
start rotation, as |w| (tau - tau^2/2D) gives for those tau; centres of mass within 0.3 mm of one body-fixed offset).

The pose comes from U::Destructible::CreateBody `0x51b730` (from CreatePhysicsBodies `0x51bb90`, ShipSmall slot 904,
for example on the attention change `0x51aa10`). The matrix it hands XPhys::CreateBodyRecord `0xbe550` is either
GetTransformRelativeTo `0x3db8a0`(component, m, TLS game time `+0x300`, space, 0) at `0x51b820` (view-cache flag
0x40000 set, or no class-0xf ancestor in the space's cached parent chain), or GetWorldTransform `0x3dde10`(component,
m, space, 0) at `0x51b975`: the composition from each link's published view-cache pose block (object `+0xe0` +
[`0x38f4ee0` on the MoveWorker] * 0x80, `+0x28`; on a miss the link's own transform at the TLS time). For an object
that no step moves, that block holds the pose of its last publication, which each client made at another tick, so
each client created the body where its own last publication left the wreck.

'sim': the call at `0x51b975` goes through a stub. On the MoveWorker in an admitted frame it becomes `0x3db8a0`
(component, m, the MoveWorker's game time, space, 0): CreateBody's own other branch, the composition up the live
parent chain (`+0x70`) from each link's own transform at the frame's time, the same on every client (diverted). The
native call still runs, into a copy, for the comparison (differs). Native calls: outside an admitted frame or the gate
(outside), a flag argument or a == b (trivial), another thread (other). Rows only where the two results differ, at
most 256 per tick, with portable keys and the component's controller vtable.

## 5 Dec: an NPC's greeting

In a busy save with player 1 walking in its yacht's cockpit among the crew, the shared runtime ID word parted: client 1
was one cue Meet_Greet_Request (and its UseCase, two MoveWorker IDs) ahead, a greeting on player 1's own client only.
NPC::Move `0x6bc420` (slot 674, on the MoveWorker) runs, each time the NPC's idle timer `+0x5d8` is due and its `+0x4fa`
is clear, the greeting test `0x6c5690` (call at `0x6bc6f9`): with an animation state (`+0x5a0`), X4's own player on
foot (Player `+0x6ab8`, the "none" position) and the NPC's attention (`+0x1ec`) at least 10, it asks `0x3dde10`(player,
m, npc, 0) at `0x6c579d` for the player in the NPC's frame and, within a distance and inside the NPC's view cone with
the player facing it, posts a U::ObjectSignalledEvent at once (`0x9cb6f0`, PostEvent `0x99a3f0` at `0x6c5985`; through
to MD: Meet_Greet_Request). The timer, the draws (move_rng), the attention and the animation plays agreed on the
clients; the pose did not: `0x3dde10` composes each link from the published view cache, which client 1 renders around
its own player and client 2 does not, so a test at its threshold answered on one client only. The call at `0x6c579d`
goes through the same stub logic. Pins: the test's head through its first test (0x78 bytes) and the site's window
(0x20 bytes from `0x6c5793`), both the same bytes in the hotfix.

## 5 Dec: NPC to NPC

The rerun with the second site still parted at the same tick; the cue's stack was the player branch's post, and all 54
greeting tests were diverted on both clients. The test's other branch: the player farther than the greeting distance
but within twice the option `+0x6100` of [`0x6cf1538`], the NPC in a room (an ancestor of class 0x54), it walks the
room's other NPCs; for each one whose published view-cache flags (`+0x11c` of its bank, 0x10000: connected) are set
and whose `+0x4fa` is clear it asks `0x3dde10`(other, m, npc, 0) at `0x6c5c90` and, within 5 m, the other inside the
NPC's 30-degree cone and facing it, posts the same event for that other (`0x99a3f0` at `0x6c5ea8`) and sets the other's
idle timer (`0x6a0d90`). That call goes through the stub too. A greeting site's call whose answer is within 10 m gets a
row even when both answers agree (kind=near), so a split's call can be compared between the clients.

## 6 Dec: the view word test

The same branch's view word test at `0x6c5c3f` (test dword [bank * 0x80 + other + 0x11c], 0x10000) reads the publish's
(`0x3d46b0`) copy of the live byte `+0xd1`, in the bank UniverseFrameUpdate rotates once per frame, after the frame's
step if it had one: whether a step reads what the step before wrote depends on how this client's frames fell between
the steps. 'sim' swaps the test for the live byte: the ten bytes after its opcode (`0x6c5c40`, one 16-byte block, one
compare-and-swap) become test dword [rdi + 0xd0], 0xff00; nop (the byte `+0xd1`, the same flags for the jump after it).
'observe' leaves the test alone. Status active= (swapped) and active_differs= (NPC calls whose other's published bit and
live byte disagree; the published one read as X4 does: TLS `+0x314` picks `0x38f4ee0` or `0x38f4eb4`).

## Pathing's reference tests read the live connected byte (native_gate_body_pose_refs, 15 Dec; C 84271483c)

X4's path reference setter (`0xe93fd0`) refuses a new reference whose published view word lacks `0x10000` (connected)
at `0xe943a6` and stores none; the target check (`0xe8d850`) builds a TargetInvalidEvent on the same test at `0xe8d92e`.
That word is the publish's copy of the live byte `+0xd1`, rotated once per frame and only for what a frame republishes.
A joiner's load leaves the bit clear in about half of all view words (hot join R7r: 425,873 words), so its docking ships
lost their carrier reference every other step on the joiner alone and stood about 14 km off. With 'sim' and the switch
(default on) both tests read the live byte as the greeting test does: the ten bytes after each opcode become
test dword [rax + riz + 0xd0], 0xff00 (a SIB byte, so every changed byte lies in one aligned 16-byte block: one
compare-and-swap each). A changed test stops the gate (181); restore leaves a foreign one and takes it back once it is
ours again. Status refs= (both swapped). gate.body_pose_refs(1|0) is set before gate.body_pose.

## The dock limit's list is filled by X4's refresh alone (24 Dec)

A ship that leaves a dock keeps the dock's speed limit through the exchange of its controller (body_pose/dock_contact.h):
the hook in `0x7dae80` remembers which ships asked in a step, and that list decides the limit of the next step. The HUD's
questions were kept out by the phase they run in. Still two PCs of one session counted differently, one more here, two
more there, with equal whole-world records before and after (a game of 14,900 steps); in six replays of one start the
counts of steps 5 and 6 were 9|1, 3|2, 12|15, 0|13, 0|0, 0|0. So a PC's own view asks outside those phases too; by
reading the player's camera (`0x97ee40`) and the glow and the jets of engines (slot 822) can.

It changed no limit: X4 builds the flight controller (`0x6e0160`, `0xea4a00`, `0xea8cf0`) and refreshes the limits in there
while the ship still holds its undock controller, so the simulation enters the ship itself in the step of the exchange
(read in the code). But a list that a view can write to is one change away from a split, and unequal counts hide a real
one. Now the hook looks for the refresh `0xea1e80` on the stack. Only its question counts (`undock=` of BODY_POSE, equal on
every PC) and enters the list; everybody else gets the same answer and is named once in the log (crash note `DOCK_ASKED`,
X4's functions above the question).

## Counted: neighbours left out of a ship's list by the drawing copy (25 Dec)

A ship steers round the neighbours in its own list. X4 fills that list from the radar's contacts with `0x10ac970`, and both
copies (`0x10ac970`, `0x10acb00`) drop a contact whose published view word lacks bit 0x10000, 'connected'. The word follows
the live byte (+0xd1) only when a PC publishes the object: a PC that draws more slowly, or one that joined late (half of its
words are clear), can leave a neighbour out that another PC keeps. Then the ship flies round it on one PC alone. Read in the
code, not yet seen in a game.

body_pose/dodge.rs counts it at X4's three calls (the refresh `0xeaf8c7`, the radar's publish `0x10b15a9` and `0x10b165a`):
the copy runs as it was, then each contact is held against the live byte. BODY_POSE says dodge=1 when it counts (else
dodge_off= names why), dodge_lists= by call lists/contacts/gone/left out/kept, dodge_sums= over the pairs taken, dodge_order=
over the lists in their order (equal sums with an unlike order: the same neighbours, another order), dodge_rows= rows and
notes without room. BODY_POSE_ROW kind=left_out|kept names the ship (a) and the neighbour (b). 'left out' or 'kept' above 0
is the fault. In a session whose sectors have owners each PC fills the lists of its own ships only, so the sums are each
PC's own there.

## A dead neighbour is in nobody's list (27 Dec)

The counter found the other half of it in a game (0295z-2-01, busy save, two Windows PCs, five worlds): 'left out' 0 everywhere,
but X4 takes 140 to 730 neighbours a world that are out of the world already, since the drawing copy still calls them
connected. In three of the five worlds six such pairs were taken on the host alone: there something (picture, HUD, sound) still
held the thing, on the other PC it was freed and X4 did not find it. 'gone' + 'kept' was one number on both PCs in every row, so
the living byte is alike and only who still holds the thing differs. Behind the copy X4 asks size, class and the published
parent, then the thing stands in the ship's list with its place: one PC's ship can give way to it. No world parted by it here.

In 'sim' with native_gate_body_pose_refs both tests (`0x10aca66`, `0x10acc18`) jump to ours: X4's own test, then the live byte,
and both must say yes (body_pose/dodge.rs, dead_set). It takes out and never adds: a thing not yet published has no published
parent either, and X4's next test asks for that one. BODY_POSE says dodge_dead=1, and dodge_lists= has two more
numbers: 'taken out' (dead, still held here, and X4's word would have taken it: the cure at work) and 'apart' (dead, still held
here, left out by X4's word itself). Which of 'gone', 'taken out' and 'apart' a dead neighbour counts to is each PC's own, their
sum is not; 'kept' must stay 0 and dodge_sums and dodge_order must be alike. A session refuses to arm when a test is not X4's
(stage site or dodge_cas). `X4MP_DODGE_DEAD=0` leaves X4's two tests and counts all the same (the red half of a
comparison); the host's value goes to every player.

The forced pair: X4MP_DODGE_TEST_HOLD=1 on one PC (body_pose/dodge_hold.rs, off in every game) keeps a reference to everything
that stood in a ship's list once, so there every dead neighbour is still found and on the other PC none is. With
X4MP_DODGE_DEAD=0 the lists part by that, with our tests they must not. dodge_held= says how many things are held.

Behind the copy X4 asks whether the neighbour is in the ship's cluster (class 0xf), and climbs the drawing copy's parents for it
(`+0xe0` of the bank), not the live ones. dodge_drawn= counts the neighbours and ships whose two ways up end at unlike clusters,
and sums the pairs (body_pose/dodge_drawn.rs, the refresh's call alone): unlike on two PCs, one of them has a neighbour that the
other has not. It only reads; there is no cure for it, since no game has shown it.

# Solver init: history

The modules: `determinism/flight/solver_init.h` and its generated table `solver_init_sites.h` (before the move
`lockstep_solver_init*.h`). Newest last.

## 2026-11-28: the motion solver started from heap residue
A navigation Agent hands the velocities its flight model wants to its motion solver (Agent `+0xf80`). The Agent makes
the solver at its first steering step: X4's allocator gives 0x18f60 bytes and the solver's constructor builds it; a
PlayerController keeps its own solver in place at controller `+0x3b0..+0x1930f`, built by the same constructor from
three places. The constructors write 78,114 of the 102,240 bytes; the rest keeps what the heap or the controller's
memory held before, which differs per process, and a new solver's first steps read some of it. Seen in a two-client
showcase take (a third X4 beside them): a fighter launched from the players' carrier at tick 1,405, and at 1,408 its
GenericSteeringBehaviour's arrival helper, with every input equal on both clients, took another per-axis vector from
the solver (the JPM Omega at solver `+0x6a08`), and the wanted velocity took one of three exact values. The fighter
parted by a millimetre and the session split (runtime IDs at 1,612 / 1,621, or at 1,407 on another build).

## 2026-11-28: the same pattern elsewhere
An audit found that X4's allocator does not clear, and its constructors leave fields and padding unset in many
simulation objects: the Agent (0xf90 bytes, 279 unset), the linear and highway flight models (100 of 0x4c0, 53 of
0x270), the steering behaviours, movement controllers and their JPM profiles, AI script contexts, and components
(ships, stations, modules: the factory's 0x4bf8-byte blocks and the loader's 0x8e8). Which of those bytes a later step
reads before writing is not known for each; each one is a way for heap residue into the world. So the pinned
allocations of those families (`solver_init_sites.h`, generated from the pinned build and checked by a local audit
validator: a constant size, then the block's constructor) return zeroed blocks. First 2,621 sites; then 2,299, after
the inline-built blocks inside functions other modules pin were left out (those modules' pins may read the bytes
directly, as the speech module's pin did for two of them).

## Where the fill happens
At the allocation, before X4 stores anything into the block (calloc for those sites). Each site's allocation call
goes through a thunk of its own (`mov r11d, site; jmp`) to the allocation stub, which calls X4's allocator on a frame
of its own (the allocator's fifth argument, its only stack argument, copied; rcx, rdx, r8, r9 as the site gave them),
then `sinit_alloc_post(block, site, requested size)`, which fills the requested size when it is the site's pinned size
(another size counts as `other_size` and is left alone) and returns the block. Filling at the constructor call instead
overwrote what X4 had stored inline between the allocation and that call (a std::string's empty state before its
assignment, list heads: 21 sites, dropped since by the table's checker). The three in-place controller solvers have no
allocation: their constructor call goes through the constructor stub, which fills the solver's bytes (rcx is
`lea rcx,[this+0x3b0]` inside the controller's own constructors; nothing of the controller is written at
`+0x3b0..+0x1930f` before that call) and jumps to the constructor with rcx, rdx, r8, r9, xmm0..xmm3 and the call's own
stack. The allocation stub has unwind data (RtlAddFunctionTable).

Modes: true (zeros); 'measure' (a diagnostic: the fill is 0xa5, and one tick later the first instances per site are
read back: the bytes still 0xa5 are those nothing wrote, SOLVER_INIT_ROW); 'cross' (a test: slot 1 fills zeros, every
other slot 0xa5, so a client pair parts where a residue byte matters); 'verify' (never fills: counts each site's
allocations, SOLVER_INIT_SITE).

Pins: every site's window (the size load to the end of the constructor call) at the arm, and SINIT_CHECK_PER_TICK of
them at each gate tick in turn; every site must hold its patched call to our page (and its other call original) and
the page our code at every tick (stop 254, `site_changed` / `block_changed`); restored at stop; other modules' pins see
the original bytes. Armed before the first frame on the UI thread, on every client and a joiner alike.

## 2026-11-29 .. 2026-11-30
The fill byte of 'measure' and 'cross' became a diagnostic key (0xa5, close to zero as a double; 0xff, NaN). The
release line's probe calls `gate.solver_init()` with no arguments: that form arms what the release line armed, zeros
at its four motion-solver sites only, every other family unpatched, so an overlay built from the release line keeps
its behaviour with a newer DLL.

## 2026-12-02: both X4 builds
The sites map through the build table; the original call bytes are computed per build.

## 2026-12-06: check turns
The gate's heavy checks run every 16th tick; this module's full ownership check is one of those turns
(`SINIT_OWNED_DUE`), while 16 site windows are re-hashed every tick.

## The table (solver_init_sites.h)
Per site: call (the first call after the allocation with the block in rcx: the constructor, or a member function for
blocks X4 constructs inline), alloc (the allocation's call; 0 for the in-place controller solvers), ctor, size, the
pinned window from the size load to the end of the call (SHA-256 with both original calls), and the family: 0 pathing,
1 movement, 2 AI, 3 physics, 4 JPM, 5 components, 6 motion solvers, 7 inline (blocks X4 builds inline, no constructor
call: the allocation's block is given a vtable at +0 before a ret or jmp, within 0x400 bytes). Left out: 322 inline
sites inside functions whose RVA another gate module's code names. Sorted by call. A site needs only the size load
`mov ecx, size` with nothing else writing rcx before the allocation; the allocation stub also checks the requested size
at run time. The checker's other rules belonged to the earlier fill at the constructor call: two sites ran on the
container rather than the new node, and 21 wrote the block inline first.

## 2026-12-24: towed ships (solver_init/tow_state.h)
A counted session with the players apart and sector loading off parted at step 24,006. MEASURED from its rows: ship A
steered round ship B, a load under tow; B's place was equal to the bit at 23,985 and its heading was not. B and its tug
had come to attention 7 in one step, 22,780.

READING (9.00): `TowingMovementController` (vtable 0x2b96cc8) answers from its tug while the tug is not active at its
attention (0x3e6a10: below 7). Its pose getter 0x8c1630 (slot 6) and velocity getter 0x8c1960 (slot 7) then write the
answer into the controller, +0x20..+0x5f and +0x80..+0x9f, for whatever time the asker names; the clock +0x60 stays. The
step 0x8c1ab0 (slot 33) does nothing until the tug is active, and then goes on from the stored pose, velocity and spin;
the change of space 0x8c2420 (slot 34) does so at any attention. Nothing pulls the heading back and nothing damps the
spin, so what the last question left stays for good; the place is made by the rope and comes out the same. Who asks last
is each client's own: the picture, the map, the publishing.

The cure: both getters run on a copy of the controller. Where X4 starts from the stored state it is set from the tug
first, at that step's time, with that time in the clock: at slot 33 when the tug is active and the clock is older than
the last step, and at slot 34 when the tug is not active or the clock is older. The box question 0xe28bd0 (slot 31) reads
the stored state too and gets a copy made at the time it asks for.

All 59 movement controllers were looked through for getters that write: towing (both), StopAndAlignController's pose
(0xe298d0, once, when its target is gone: the published place), MassTrafficMovementController's cached lane (its passes
are joined, mass_traffic.md) and the player's own controller.

The step check never saw it: the motion digest read nothing of a towing controller and called it one of an unknown
kind. It now reads the pose, the velocity and the spin of every load that flew in the step (its clock is the step's
time) and keeps the marker for the others.

Switches: X4MP_TOW_STATE=0 is X4 as it was; X4MP_TOW_ASK=N asks once more for 0.1 s ago after every question, on client
N (with the cure off this parts the two clients at the first load that comes to attention 7). The
SOLVER_INIT row: tow, tow_starts, tow_spaces, tow_boxes, tow_differ (X4's getters asked at the same time and space gave
another state; must stay 0), tow_asked, tow_kept (questions that would have changed the state).

Between the tug's rise to attention 7 and the load's next step, and for a load below attention 5 (no step at all), X4
answers from the stored state. As X4 was, that state was a moment old, the last question's; with the cure it is as old
as the load's last step or change of space (found by the second reader). A question therefore gets a copy made from the
tug as long as the load's clock is older than the last whole step's time. The gate's tick notes that time from X4's game
clock (tow_tick). Both sides use it, the questions and the two calls that write: a thread's own previous time (TLS+0x328)
is none on a job thread, and in the first step after a load it is the time the thread was at before the load, each
client's own, so after a Resync or a rejoin one client would have set a load under way anew and another not. Row:
tow_early (such questions), tow_clock (a load's steps whose thread's previous time was not the one noted: none but in the
first step after a load).

## 2026-12-26: a question for a ship's place that ends its bond (counted)
An autopilot's ship can keep its place relative to another object. Its controller's place (0xea5a90) and speed (0xea6290)
first look at that bond (0xea3c20): when the other object's zone, live, is gone, or lies in another sector than the space
that is asked for, the question itself ends the bond. The ship is set to the place it kept (0xea5390, which queues an order
for the pathing manager with the asking thread's time) and gets its speed (0xea5790). nav_local_hold holds another call
(0xea2a20). So a HUD, a map or a picture of one client could give the simulation an order the others do not have. Found
by reading; no game has shown it. Six real games of 0.29.0 to 0.29.3.1 parted in the flight of one far ship with every
script alike; in the one that was read (a freighter just out of a dock) it was one step's way along its flight.

Both calls go through ours and X4's function runs unchanged. The BOND_ENDED row, among the status rows, so also in a
player's log around a parting: asked (questions of a bond, each client's own), and of those that ended one: sim (the
simulation or its pathing pass asked) and sum (step times ship over them), both equal on all clients; here (this client's
own phase, its HUD's helper or its picture asked: above 0 is the fault); other (any other thread: above 0 is the same
fault); last and ship (step and ship of the last of these two); tested.

X4MP_BOND_ASK=N, a test: from step 600 on client N puts one of its own questions in 200 steps for a space without a zone.
X4 then ends that ship's bond on client N alone (tested, here above 0 there): it shows that the row counts, and whether
one such order parts the worlds.

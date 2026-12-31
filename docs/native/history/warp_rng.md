# Warp RNG: history

What was found, and why the code is the way it is. The module:
`src/native/engine/determinism/random/warp_rng.h` and its parts in `determinism/random/warp_rng/` (before the move
`lockstep_warp_rng.h`). Newest last.

## 29 Oct: a ship entered a space metres apart

U::WarpEvent::Dispatch `0x9aa290` (WarpEvent vtable `0x2baa8c0` slot 2, entry `0x2baa8d0`, the image's only reference)
unpacks the event (`+0x18` target space ID, `+0x20` transform, `+0x28` warp record, `+0x30/+0x31` flags) and calls the
listener's slot 23, U::Object::OnWarpEvent `0x6cf760` (ships through `0x7ce400`), which re-parents the object into the
space (Space::AddChild `0x83a8e0`). With a warp record whose first byte is set it first asks the safe-position search
`0x835b80` for the entry point (radius record `+4`, else the object's size * 1.1; other objects of the space at the TLS
game time): the requested position is pushed out along record `+0x30`, and without one along a random direction from
two Random::FloatState draws on the thread's word (`0x8370bc` angle 2*pi, `0x8370d0` height 2 - 1), taken whether or
not a push is needed. Event delivery runs on the frame's thread word, which other consumers of the same pass leave per
client. In one long run a ship entered a space at tick 1780 on both clients 13.1/-1.42/-6.71 apart (constant
afterwards) with every pathing, flight-parameter and agent field equal through 1779; in another two ships entered at
1782 and 1783 in swapped order.

The entry is pointed at a wrapper (data only, no thunk; a compare-and-swap from the original). In admitted frames on
the MoveWorker, for a listener with a portable key, 'split' runs the dispatch on a word seeded by
`lockstep_seed(WR_DOMAIN, tick, the key, the object's warp ordinal in the tick, 0, its key class)` and restores the caller's word afterwards, also on unwind; the frame's word no
longer moves for a warp. Everything else passes through natively, counted (unmapped, foreign, not admitted). One row
per admitted warp: tick, object and target space keys, the record's flag and whether it gives a direction, the native
word at entry (per client when the word is the input), the word used, the draws taken; the same day the event's time (when it was posted) and the delivery
time. Pins: Dispatch, OnWarpEvent's safe-position block and the search's direction block. Every gate tick re-checks
entry and pins (stop 143); stop restores by compare-and-swap and leaves a foreign value in place. It shipped off by
default and is now a session default.

## 29 Oct: the poster

A warp is delivered a pass or more after it was posted, by the MoveWorker, so the dispatch cannot name its poster. The
out-of-line constructor `0x9a9d00` (Agent_UpdatePathing's four warps `0xe90baf`, `0xe9116b`, `0xe912ee`, `0xe914fd`, and
`0x36ad22`, `0x5cf1cb`) is entered through thunk slot 2976 (prologue relocated, whole body pinned at arming, tail every
tick) and notes event -> (return address, thread class, tick) in a small table that the dispatch takes the entry
from. Rows gain site (the constructor's return RVA; 0 for the inline constructions, gates and transitions), thread
(moveworker, main, pass = any other thread while a joined pathing pass runs, other; none when not seen), posted (the
tick) and zone (the target's runtime ID, also when it has no portable key).

## 4 and 5 Nov: the watch

The Linux gate keys warps the same way (its own entry, pins, dispatch, arming; the poster attribution is Windows-only
there). Watch rows, shared by both gates, for a listener in native_gate_step_trace's saved-ID list: each admitted warp
first appends a kind=watch row with the event's transform (rows, then the requested position), the warp record's
first 0x40 bytes and the 16 bytes its `+0x30` points at, and the target space; the next step trace record of the ship
has the pose after (a ship's first step after a gate jump was 1 ulp apart in x between the two gates). Then the
listener's own transform and its parent-relative one at the event's time, the gate poster's frame (A and B of the
exit transform, `0x5ce690`'s block at `0x5cf091`) and its sub-transforms at construction (GetTransformRelativeTo
`0x3db8a0`, on the poster's thread at its time, only with the function pinned).

Layout notes kept from the code: the gate poster's frame is the stack bytes below its transform (Windows A `+0x00`,
B `+0x40`, A*B `+0x80`; Linux A `+0x40`, B `+0x80`); its block computes A*B (A at `[rbp-0x70]`, B at `[rbp-0x30]`),
copies it to `[rbp+0x50]` and calls the constructor. At that construction the poster's ship and gate are in rdi and
r12 on Windows (rbx and r13 on Linux); wr_construct's asm saves them to `wr_regs`. The positions of the watch's
`rel` are [0] ship to gate (the poster's A before its clamp), [1] ship to its parent, [2] gate to its parent, [3]
ship to its grandparent, [4] gate to its grandparent; GetTransformRelativeTo writes the matrix's position and leaves
its rows, so only positions are kept. GetTransformRelativeTo(a, out, time, b, flag) maps on both ABIs (MSVC rcx rdx
xmm2 r9 `[rsp+0x20]`, System V rdi rsi xmm0 rdx ecx). OnWarpEvent's pinned block runs from `0x6cf960` to `0x6cfa64`,
the direction block from `0x836ff3` to `0x837131`.

## 8 Dec

The module became an umbrella and four parts (poster, watch, dispatch, rows), text only.

## 26 Dec

A test with sector sharing parted when one ship went into a highway a step earlier on one PC. X4 moves a ship along its
path in the ship's own update and also when somebody asks for its place at a later time, and it posts the warp from
there. `X4MP_PASSAGES=1` (off by default, a test's) writes a row for each warp of the whole game, `PASSAGE_ROW tick= key=
space= posted= site= thread= place= held= chain=`: `place` is the sum of the transform the event was made with, `held` a
warp that another PC's word decides, `chain` the callers of the constructor in X4, innermost first (5cf1cb the gate's
poster; further out ea786b the ship's update, ea5af5 a question for its place). All but `chain` must be alike on two PCs.

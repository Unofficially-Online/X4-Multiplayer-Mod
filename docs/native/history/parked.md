# Parked host: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/render/parked.h`. Newest last.

## Why a parked host

A PC that only hosts the session keeps an X4 nobody looks at. That X4 must simulate every step like every other
client, but its pictures are for no one. The module makes X4's FrameTick leave out the draw and the present of the
steps it does not show. Nothing of the simulation reads the draw: the gate's render-only frames already draw a
different number of frames on every client. The MoveWorker's render preparation (vtable slot 10) still runs; it is the
camera's work the other clients do as well, and its RNG and ID draws are split off (render_rng).

## X4's frame tick (9.00)

FrameTick 0xfa2d70, after the step's simulation (the MoveWorker's frame) has ended:

| Site | What X4 does |
|---|---|
| 0xfa339e | `cmp byte [frame+0x1e4],0 / je`: the render flag (set to 1 by the constructor at 0xf9e1c3, read only here): FlushDynamicMeshUploads 0x1034530, the render list buffer's clear 0xf46e20 (RenderFrameData_Reset) and the buffer flip |
| 0xfa33dc | the destroy queue and the release, always |
| 0xfa3446 | `cmp byte [frame+0x1e4],0` again |
| 0xfa344d | `je 0xfa346e` (74 1f). Flag 1: BeginThreadedRenderFrame 0xfa23a0, RenderPreviousFrame 0xf9ff40(frame,1) (every render pass recorded and submitted), PresentAndFrameLimit 0xfa2ba0(frame,al,0) |
| 0xfa346e | flag 0: ResourceStreamingTick 0x104d460 on `[[0x6cf2a80]+0x2520]` and 0xfa4030(frame): X4's own frame end without a picture |

The flag itself must stay 1: with 0, the render list buffer that the MoveWorker's slot 10 fills is never cleared and
grows without bound. So the first test stays as it is (uploads, clear and flip: the lists live one step as always) and
only the second changes: `je` becomes `jmp` (74 -> EB) for a step without a picture, which is X4's own path.

## Switching per step

`gate.parked(N)`: N = 0 draws no picture at all; N >= 1 draws one step of every N (30 is one frame a second, so the
window shows that the session lives). The byte is switched on the main thread before the step's FrameTick and is X4's
own again at the gate's stop. The patched flag is set before the byte is written, so a copy of the pin taken between
the two still shows X4's byte (the fingerprint copy hook `park_unpatch_copy`).

## Not with the extra frames

The gate's extra frames (native_gate_render_fps, native_gate_render_midstep) draw between the steps. The probe leaves
them out on a parked client (the defaults drop them after the stack's digest, so the session's stack is the same with or
without a parked host), and the gate stops (245, why=extra_frames) when it finds both.

## Both builds

The site lies inside the midstep module's pin of this code, so its bytes are the same on 9.00 and the hotfix at the
same distance from the pin's start.

## The menus and the walk rest, too (29 December)

A server on a rented machine (a new game, six processors, no graphics card) took 12.6 ms for a step; 2.9 of them were the
MoveWorker's slot 10, 4.6 of 28.6 on a busy save. In it X4 moved its menus and HUD (2.1 and 2.5 ms, on the helper), walked
the scene for the player's camera (1.1 and 2.2 ms, beside it) and drew the menus. The native Linux port's parked server had
long left the menus out and stayed in step. `parked/rest.rs` does it here: the probe's step runs ahead of X4's UI move by
itself since `X4MP_PIPE_HUD`, so the move can stay away without a player's command missing. The first 300 steps rest
nothing, and one step in 16 does it all as ever: X4 takes an ended shake off the player's camera nowhere but in the walk, so
without any walk the chain would grow with every hit on the server's own ship.

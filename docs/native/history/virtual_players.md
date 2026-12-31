# Virtual players: history

What was found, and why the code is the way it is. The module: `src/native/engine/players/slots/virtual_players.h`
and its Lua surface `players/slots/virtual_players/virtual_players_lua.h`. Newest last.

## 29 Oct: step 1, the player block

Design: reports/LOCKSTEP-VIRTUAL-PLAYERS-RE-20261029.txt. Every client is to run X4's own per-frame player control
path once per slot k, with the player-side state of slot k swapped in. Step 1 defined that state (the "player block"),
the swap primitives the later steps use, and a read-only live mode.

## The block's classes (9.00 RVAs; evidence in the report)

- SIM: per-slot simulation state of the stock path: the processed channels, throttle and vfunc33 state of the input
  bank (`0xd84c20` resets `0x2f4b720..0x2f4b998` from `0xd85100`, except `0x2f4b7e0/7e4`), the controller environment
  `0x6b661d0..` (`0xd8dfe0`), coefficients `0x31be630..` (`0xd924d0`) and bind state `0x31be770..`, triggers
  `0x38f0728..` (`0x7e8ef0`), the player's assist and activity (`+0x6aac..+0x6ab7`), the soft target (`+0x6dd0`,
  `0x9fcd70`) and the shoot flag (`+0x6e20`). A scope swaps exactly these.
- The camera pick block `+0x6c00..+0x6d34` (aim and picked component included) is written every frame by `0x717ed0`
  from the local camera, so it is DEVICE (found in live test A).
- DEVICE: the device stage of `0xd95180` (`0xd952fa..0xd95bdc`) and of the bank handlers: raw mouse, joystick and key
  state of the capturing client. Never swapped; the record carries what the device stage produced.
- LOCAL: this client's UI share of the controls (`0x2f4b7e0/7e4`, `0x2f4b829`).
- OPTION: user options that change simulation (autoroll, stop ship in menus, aim assist, collision avoidance assist):
  per machine. Auto roll is each player's own since 25 Dec (`pilot_stock/c_kept_flight.h`).
- SHARED: MD input locks (`0x1132900`): world state, the same for every slot.
- CONFIG: read-only tables (`0xd94700` coefficients, `0x3d19b10..` flight settings).
- Identity (observed, never swapped): the universe's player, its PlayerController (vtable `0x2c39488`), the
  controller's component (`+0x28`) and bound flag (`+0xe0`), and `0xd95180`'s reentry flag `0x38f4db4`, which must be
  0 at every scope boundary.
- A pointer region (the environment's zone) is hashed by its component's portable identity, so clients compare what
  it points to, not where.
- The hotfix build reordered these globals one by one; the build table maps every byte of the regions.

## The observe mode

Once per admitted frame, at path_release before the pathing pass is released (no pathing worker runs; slots 3/4/6 of
the previous frame are complete): gather the canonical player's block (the universe's player, its PlayerController via
`0x9fc550`), hash it per class, count per-region changes, prove the CONFIG regions constant and the reentry flag clear,
diff the guard pages around the block for writes outside the declared regions, and once take a census of the
InputMapping multimaps (every registered action, state and range handler, classified). No game write, no hook, no game
call except the pinned getter `0x9fc550`.

Neighbours: X4 globals on the guard pages that belong to other subsystems (they changed on both clients in live test
A). Not player state: masked out of the undeclared diff, their changes counted per entry. One of them (`0x31be71c`)
has no RIP-relative reference in the image and was set on one client after the controls returned. Bytes
`0x31be719..71b` are padding.

InputMapping census: every registration is static except the dynamic ones (AddonManager, CommAction, InfoAction,
BasicScanAction, TeleportLuaAction). Nodes: `+0` parent, `+8` left, `+0x10` right, `+0x20` key, `+0x28` handler; the
map object's `+8` is the root, as `0x1255cd0` walks it. The census is retried while the input object settles.

## Scopes

While slot k's scope is open, the live SIM regions hold slot k's state and slot k's store holds the canonical (slot 1)
state. Only the MoveWorker opens a scope, never nested, never inside `0xd95180` (reentry flag 0), and leaving must give
back exactly the canonical bytes it took. A slot's store starts as a copy of the live SIM block; the stock reset path
of a newly bound controller then rewrites it inside its own scope.

## Step 3 spike: 'construct' (stop reason 160)

At the first pass at or after the given tick (path_release, the frame thread that runs MD, AI scripts and every other
simulation creation; the pathing pass joined), one second U::Player built by X4's own factory, unparented and unseated:
ComponentFactory::Create `0x8e0250(universe, &out, parent 0, connection 0, 0, 0, macro of the universe's player
(+0x60; class +0x44 must be 0x4c), 0, activate 1, 0, 0, "", "", "", 0, mode 0, post-init 1)`, exactly as
Universe::CreateComponent (`0x338660`) calls it for runtime creations. Case 0x4c allocates 0x8a7e0 bytes (`0x879bc0`)
and runs the Player constructor `0x6fa0b0` -> `0x6fa8e0`. Its side effects, undone or accounted:
- universe `+0x230` = the new player and the old player's reference dropped (it would be destroyed if the universe held
  the only one, so fewer than 2 references is refused): put back, the old reference restored, the new player's
  universe reference dropped (the factory's out reference stays ours);
- two Random::FloatState draws from the calling thread's TLS word (slot 0 `+0x318`): the word is put back, so the
  simulation stream is unchanged;
- `*(0x6cf1580)+8` (a flag from the new player's macro data) and `0x38f0719` (the context flag of `0x730df0`): put back;
- three input context requests (contexts 9, 10, 6, requester 6) and the 0x46 one of `0x730df0`: already present,
  refused by InputMapping with a log line, nothing changes;
- the UniverseID (AssignNewID in Component::Component), the owner change to the ownerless faction (`0x554a70`:
  ChangedOwner events on the unparented player), Player::vfunc578 (HelmetMovementController, `0x8e8450`): the same on
  every client at the same point of the same frame; three RenderStateRequester objects: presentation, per client.

The canonical player block must be byte-identical before and after; guard-page bytes the call changed are counted.
Afterwards every pass checks that the singleton is still the canonical player and the new player intact and
unparented; the new player is kept (one reference) for the rest of the process. Seating it needed the scope of step 4
(`0x716670` and `0x70e630/0x70dc50` assume "the" player). The factory call (`vps_make`) is what the pilot slots use
today to make players 2..N.

30 Dec: the count of player 1's references is no reason to stop any more. `vps_make` looked at it once before and once
after the call and stopped the gate (161, `p1_refs`) when the two were unlike. A thread of X4 may hold player 1 for a
moment at either look; a film game of four players lost player 2 that way in the first step of the take, and the row did
not say by how much. What the factory itself does to the count is in its pinned bytes. Now unlike counts are counted and
printed (`p1_held=before/after/calls that saw them unlike` in the slots' part of the row); fewer than two references
after the call is still a fault.

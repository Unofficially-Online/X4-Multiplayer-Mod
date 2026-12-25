# Player timer: history

The module: `players/player_timer.h` (Linux twin: `linux/gate_player_timer.h`, same logic, its own slot, offsets,
pins and hook). Newest last.

## 29 Oct: the fleet rebuild timer

`U::Player::vfunc674` `0x7113e0` (the player entity's Move: vtable `0x2b329a8` slot 674, entry `0x2b33eb8`; called by
Positional::Move `0x748650` inside the occupied ship's keyed scope) checks the deadline Player `+0x8a538` against the
thread's game time (TLS slot 0 `+0x300`) at `0x71335b`. Once due it walks the fleet rebuild records (tree `0x6cf1870`,
`0x56f800` per record: 'reconstitute_fleet' for player-faction fleets) and re-arms it as time + 60 + FloatState(TLS
`+0x318`, 10) at `0x7133e0..0x71340b`. The first deadline comes from the Player constructor `0x6fa8e0` (time + 10 +
FloatState(word, 10) at `0x6fae62..0x6fae91`, drawn unkeyed while loading), and the save import (vfunc568) does not
restore it, so each client starts with its own.

Seen with the draw watch in a long run: the first check ran at tick 707 on client 2 and 1135 on client 1 (both 10..20
s after loading), each one FloatState draw in the ship's scope on that client only, so the ship's word parted.

The fix points the vtable entry at a wrapper (data only, no thunk; a CAS from the original) that, at the first call
per Player object on the MoveWorker in an admitted frame, sets the deadline to that frame's time + 15 s (the
constructor's 10 s plus half its jitter) before running X4's Move. The first check and its re-arm draw then come on
the same tick on every client, and the re-arm draw is keyed by the scope it runs in. The autopilot failure deadline
(`+0x8a540`, 'autopilot_epically_failed' `0x72c720`) also starts from a constructor draw, but the import restores it
(`0x6fd6be`); it is left alone and reported (autopilot_due=).

## 4 Nov: Linux twin

The Linux gate got the same timer on game time.

## 16-17 Nov: the players' Moves

Players 2..N are U::Player objects too. The wrapper became the place where their Moves run in their own slot's scope
(docked seats, walking), where the Moves X4 itself does not reach in a frame (parked slots) run after X4's own
player's, with X4's per-object driver's work (`0x748120`) run before each.

## 27 Nov and 5 Dec

The hazard check's hooks run before and after every player's Move on the UI thread. A slot's crowd agent gets its own
index right after its scope opens (the stuck NPC walk at a station without player 1). A slot's player has no portable
ID; its place in this module's table stands for it as the key of its Move's draws (the players' Moves come in slot
order).

## 24 Dec: the look for fleets belongs to the step

The first deadline alike is not enough. Measured in the logs of two kinds of session:

- **Dynamic sector loading on:** from step 46 on a PC runs only its own player's Move. PC 1 looked at 415, 1916, 3194
  and 4539, PC 2 at 445, 1967, 3251 and 4639.
- **A late join, loading off:** the joiner's object is new to the table, so its deadline was set anew at its join + 15 s
  (due 4873.04 on the joiner, 4643.07 on the host).

The look draws nothing any more that others read, but it tells the scripts of a fleet that waits for ships
(`0x56f800` posts 'reconstitute_fleet' on the universe's player, delivered at once), and those order the ships. With a
fleet waiting the PCs ordered them at other steps.

Now `fleet_pass.rs` looks from the slots' live pass at every step that is 900 modulo 1800, the same on every PC and
right from a joiner's first step: every company once (X4's player for its own, the first slot of every other one, in
that slot's scope and company), its fleets in the order of the leaders' portable IDs. In the Move the company was
always X4's player's, so a fleet of another player's own company was only logged ("non-player faction") and never
rebuilt; and players of one company told the scripts of one fleet once each. While the session looks, every Move first
sets X4's own deadline a minute ahead: X4's look never comes due, and goes on by itself after the session.

The row: `fleet_looks`, `fleet_asked` (fleets with fleet units, the only ones X4's function does anything for),
`fleet_refused` (a scope or a company refused), `fleet_unkeyed` (a leader without a portable ID), and of the
last look that found a fleet `fleet_at` (step) and `fleet_sum` (its keys): equal on every PC. `fires` stays 0. Not on
Linux yet: the C twin keeps the deadlines.

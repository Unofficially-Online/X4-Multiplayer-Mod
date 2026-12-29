# Script RNG hooks: history

What was found, and why the code is the way it is. The module: `src/native/engine/determinism/scripts/md/script_rng_hooks.h`. Newest last.

## 2026-10-28: no new thunk
The script RNG's scopes ride on hooks the gate already owned: ExecState_Run's entry (npc_rng.h, installed here when no
NPC option did), the run range and the AIScriptContext event slot (interrupt.h, both from native_gate_interrupt_diag).
Two more entries need no thunk, only a pinned swap of a vtable data pointer: MD::Cue slot 565 (a 5-byte tail jump into
MD::Cue_CheckConditions: event-driven cue conditions) and AICallStackContext slot 565 (the global interrupt handler
conditions of a context's call stack). CheckConditions is also called directly by MDScheduler_Update (timed checks),
Cue_EnterWaiting and Cue_RaiseCueEvent (signal and activation listeners); script_rng_md.h scopes those.

Arming is once at boot, before the load, and idempotent on a loading-UI reload with the same values. It needs the
interrupt and nested action hooks and the world identity map. Key mode refuses the other script RNG writers (the AI,
interrupt and NPC RNGs); the boot-phase bit refuses the boot RNG anchor, because an anchor written inside a keyed scope
would be undone by its restore.

## 2026-10-29: caches and options
The status row gained the cache hits and misses, self-time per tick, created-ID counts and the options.

## 2026-11-09: the hot joiner's NPC events
While a hot joiner is between its load and its admission, an MD cue does not hear the "NPC created" event keyword set
by the join (native_gate_join_mute_load_npcs, a join default): the check is skipped and the cue stays waiting.

## 2026-12-02: both X4 builds
The vtable entries and pins map to the hotfix build through the build table.

## 2026-12-27: a mod's scripts and the guest's load
A guest who joins a running game loads the host's save alone, and a load tells every script that a game was loaded. A
large mod then ran its set-up on the guest's PC only and left four waiting steps there that the others had none of.
Between the load and the admission the scripts of the session's mods no longer hear that word
(native_gate_join_mute_mod_load, a join default; the JOIN row's mod_load=on:cues:signals). X4's own scripts hear it, and
so does everybody at a Continue or a Resync, where every PC loads. A second door was read by another lane before any
game: X4's Setup script hears the load and signals its Start, which many mods wait for; that signal is delivered from the
script scheduler before the admission. It is kept from the mods' cues too (md_timed_silent), by its sender only.

The first game with it (a late guest, 0296m6) kept nothing back (mod_load=1:0:0) and the mod's set-up ran on the guest's
PC all the same. The event was the wrong one: 'game loaded' is posted, the joiner's boot hold keeps it, and no script on
the guest heard it. A load also says 'player created', at once and past the hold, like the NPCs' events; most mods wait
for either word (a continued game showed those steps twice, the steps that wait for 'game loaded' alone once). So the rule
no longer goes by the event's name: between the load and the admission a mod's cue hears no event but another cue's.
What the session had due at the join is given back after the admission and is heard then.

## 2026-12-27: 'player made' for a body our build puts into a room
In the late guest's game (0296m13) a mod set itself up once more on both PCs, some 23 steps behind the hand-over. X4 posts
'player made' when a player's place changes from none to a room (its change of parent), which in its own game is once a
load. Our build takes the bodies of slots 2..N off the tree while anybody is on foot or a join is saved and puts them
back when all sit, and connects each at its first seat; X4 said 'player made' at every one. All games with a second
player had the mod's set-up again 1.2 s into the game, and one with six walks connected the body seven times. It was
alike on every PC, so nothing parted; but a mod's tables for its running trades were emptied each time. X4's own scripts
never listen to the word. pfbody_guarded says when it puts a body into a place (script_rng_player_made), and no cue hears
the word in that step or the next (script_rng_cue_muted). The load's own word is heard as before. Status made_unheard=.

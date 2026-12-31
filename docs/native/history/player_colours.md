# Player colours: history

The module: `players/player_colours.h`. Newest last.

## 27 Nov: players identifiable at a glance

The requirement: the other players' ships, and their figures on foot, identifiable at a glance, each in its player's
colour (the probe's palette, the chat names' too: colours X4 does not use on its HUD, radar or map; the 16 colours
come from the probe at the arm, this module holds none of its own); a player's own ship stays as X4 draws it; a
player's fleet (the ships its ship commands) in a lighter tint of its colour.

Where X4 9.00 picks those colours:
- HUD brackets: ui/core/lua/targetsystem.lua, in its own Anark Lua state (the probe's globals never reach it, see
  own_throttle). Each frame's updateTargetElement asks C.GetRelationStatus4 (`0xb06640`; the script is its only
  caller) and colours the element, its icons and its texts from config.relationColor[relationStatus + 1] (0 hostile, 1
  enemy, 2 neutral, 3 friendly, 4 member, 5 the player's own property, 6 unknown), or from the owner's faction colour
  when the HUD's faction colour option is on and the answer names an owner. In coop every player's ship is the player
  faction's: 5, green.
- Radar and map: U::UniverseMapBehavior's icon colour `0xdb6770` (the HUD radar's U::RadarBehavior is built on it; 15
  calls and the wrapper `0xdb6a00`): an 8-byte colour (ARGB, then the glow as a float) from the palette its caller
  passes (r9; `+0x40..+0x88` the relation colours, the player location's variants among them), or from the owner
  faction's colour when the map's faction colour filter is on.
- Map lists: menu_map.lua's getContainerNameAndColors and getObjectColor (the probe wraps them).

The design, for the objects of this client's colour set only (every other slot's ship, the ship its player sits in,
its player entity and its stand-in figure on foot, codes 1..8 = the slot; the ships those ships command, codes 9..16):
- GetRelationStatus4's entry goes through the page: X4's answer, then relationStatus 6 + code and no owning faction (so
  the slot's colour wins over the faction colour option too), but only while the target system's own Lua knows those
  statuses: config.relationColor[7 + code] is put into its environment by the probe's chunk, which the gate runs there
  itself.
- The Anark scripts' getElapsedTime (`0x13a28d0`, a lua_CFunction; the first call of the target system's onUpdate,
  before any GetRelationStatus4) goes through the page too: it looks at its caller's environment, runs the chunk once in
  a target system's (config.relationColor[6] there, the marker not yet), and notes whether the caller's environment has
  the marker. GetRelationStatus4 answers a new status only while that note is set, so a target system without the
  entries (a reloaded UI before its first frame, a chunk that failed) gets X4's answers.
- `0xdb6770`'s entry goes through the page: X4's answer, then for those objects, when it is one of the palette's
  relation colours, the code's colour with X4's alpha and glow. The faction colour answers and every other object stay
  X4's.

Nothing else changes: no owner, relation, order or script sees a thing (census equal). The page's entry patches are
invisible to the other modules' pins (they read X4's bytes through `pcol_unpatch_copy`).

## 30 Dec: a code names a colour, not a slot (/color)

A player chooses the colour the others see it in (`/color blue`; tools/dev/native_gate_chat_core.lua `K.colors_of` decides,
docs/PLAYTEST.md "/color"). The colours are twelve, so the codes became 24 (they were 16): 1..12 a colour for a player's own
objects, 13..24 its tint for the fleet; the target system's statuses 7..30. The probe's chunk puts all 24 entries in at the
arm, so a change of colour is only the next set: nothing is armed, patched or run again.

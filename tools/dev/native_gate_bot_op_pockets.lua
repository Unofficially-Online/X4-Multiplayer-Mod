-- Plan op 'pockets' (a fixture of the sharing games; the op registry of tools/dev/native_gate_mission_bot.lua):
--     {tick, 'pockets', FACTION}
-- Every pilot of a small or medium ship of FACTION (a faction id such as 'argon') that flies where FACTION is the police
-- gets a ware FACTION forbids into their pockets and is told to halt, as a police ship does. The game's own script then
-- has them throw it out ('drop_illegal_inventory'), and sixty seconds later all are let go. Why: in a sector with an owner
-- that script runs on the owner's PC alone, which tells it (engine/perf/sector_owner/drops.rs, FROM_POCKETS), and in no
-- game so far a pilot had anything of the kind (sown_dr_pockets 0).
--
-- CANONICAL: the op is in every client's plan at the same tick, as the probe's own call. It decides only from its
-- arguments and changes the world only through MD: a signal on the galaxy, which the cue Pockets of
-- tools/dev/native_gate_bot_op_pockets.xml answers on every client alike. Each is halted in the name of its own ship (see there).
-- Rows: the op's result in UI_REPLAY_SCRIPT, the cue's MT_POCKETS (halted=) and MT_POCKETS_END (left= who still has it).
local M = X4LAN_MISSION_BOT

M.POCKETS_SIGNAL = 'x4lan_pockets'

function M.pockets_call(entry, tools)
 local faction = entry[3]
 if type(faction) ~= 'string' or not faction:match('^%l+$') then
  return 'refused faction_invalid'
 end
 if faction == 'player' then
  return 'refused faction_is_a_player'
 end
 if not (tools.session and tools.session.slot_signal and tools.slot_lua) then
  return 'refused no_session'
 end
 local found, ship = pcall(tools.slot_lua, 1)
 if not found or ship == nil then
  return 'refused no_ship'
 end
 return tools.session.slot_signal(1, M.POCKETS_SIGNAL, 1, {faction, ship}) .. ' ' .. faction
end

M.op{name = 'pockets', canonical = true, call = M.pockets_call}
